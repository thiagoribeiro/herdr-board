//! What an agent is doing right now, read from its own saved conversation (Claude, Codex, pi): the last tool or command
//! it started, whether the result came back, whether it asks you or has finished, and when. Read a little at a time:
//! the bytes written since the last look, kept per file. Nothing here decides a task's state; the Watcher only asks
//! for words (`line`) and goes to the screen when there are none.
use super::read_turn::{when, TAIL};
use crate::json::*;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Doing {
    /// A tool or command was started and has not answered yet.
    Tool,
    /// A tool answered: the model is on its next step.
    After,
    /// It asks you something (a question, a plan to approve).
    Asks,
    /// It ended its turn.
    Finished,
    /// A prompt just went in, an error or an interruption: nothing clear to say.
    #[default]
    Unclear,
}
#[derive(Clone, Debug, Default)]
pub struct Activity { pub doing: Doing, pub tool: String, pub detail: String, pub at: i64 }
impl Activity {
    fn to(&mut self, doing: Doing, ts: &Value) { self.doing = doing; let at = when(ts); if at != 0 { self.at = at; } }
    fn tool(&mut self, name: &str, input: &Value, ts: &Value) {
        self.to(Doing::Tool, ts);
        self.tool = name.to_string();
        // The one input that says what it works on, whichever program wrote it.
        self.detail = ["command", "cmd", "file_path", "path", "pattern", "description"].iter().find_map(|k| input.so(k).map(crate::text::squash)).unwrap_or_default();
    }
}

fn step_claude(a: &mut Activity, e: &Value) {
    if e.b("isSidechain") { return; }
    let (m, ts) = (e.at("message"), e.at("timestamp"));
    match e.s("type") {
        "assistant" if e.b("isApiErrorMessage") => a.to(Doing::Unclear, ts),
        "assistant" => match m.arr("content").iter().find(|c| c.s("type") == "tool_use") {
            Some(c) if ["AskUserQuestion", "ExitPlanMode"].contains(&c.s("name")) => a.to(Doing::Asks, ts),
            Some(c) => a.tool(c.s("name"), c.at("input"), ts),
            None if ["end_turn", "stop_sequence", "max_tokens", "refusal"].contains(&m.s("stop_reason")) => a.to(Doing::Finished, ts),
            None => {} // text or thinking on the way to its next step: what was clear stays
        },
        "user" => a.to(if m.arr("content").iter().any(|c| c.s("type") == "tool_result") { Doing::After } else { Doing::Unclear }, ts),
        _ => {}
    }
}
fn step_codex(a: &mut Activity, e: &Value) {
    let (p, ts) = (e.at("payload"), e.at("timestamp"));
    match (e.s("type"), p.s("type")) {
        ("response_item", "function_call") => a.tool(p.s("name"), &serde_json::from_str(p.s("arguments")).unwrap_or_default(), ts),
        ("response_item", "local_shell_call") => a.tool("shell", &json!({ "command": p.at("action").arr("command").iter().map(text).collect::<Vec<_>>().join(" ") }), ts),
        ("response_item", "custom_tool_call") => a.tool(p.s("name"), &Value::Null, ts),
        ("response_item", t) if t.ends_with("_output") => a.to(Doing::After, ts),
        ("response_item", "message") if p.s("role") == "assistant" && p.s("phase") == "final_answer" => a.to(Doing::Finished, ts),
        ("response_item", "message") if p.s("role") == "user" => a.to(Doing::Unclear, ts),
        ("event_msg", "task_complete") => a.to(Doing::Finished, ts),
        ("event_msg", "turn_aborted" | "error" | "stream_error" | "task_started") => a.to(Doing::Unclear, ts),
        _ => {}
    }
}
fn step_pi(a: &mut Activity, e: &Value) {
    let (m, ts) = (e.at("message"), e.at("timestamp"));
    if e.s("type") != "message" { return; }
    match m.s("role") {
        "assistant" => match m.arr("content").iter().find(|c| c.s("type") == "toolCall") {
            Some(c) => a.tool(c.s("name"), c.at("arguments"), ts),
            None => a.to(if ["stop", "length"].contains(&m.s("stopReason")) { Doing::Finished } else { Doing::Unclear }, ts),
        },
        "toolResult" => a.to(Doing::After, ts),
        "user" => a.to(Doing::Unclear, ts),
        _ => {}
    }
}

/// What was read of one conversation file: how much of it, and what it said so far.
struct Mark { len: u64, pos: u64, skip: bool, a: Activity, touched: i64 }
impl Mark {
    /// A file seen for the first time (or cut shorter): only its tail is read, without the line the cut went through.
    fn tail_of(size: u64, now: i64) -> Mark { let pos = size.saturating_sub(TAIL); Mark { len: 0, pos, skip: pos > 0, a: Activity::default(), touched: now } }
}
static SEEN: LazyLock<Mutex<HashMap<PathBuf, Mark>>> = LazyLock::new(Default::default);
/// How long a file nobody asks about is remembered.
const FORGET_MS: i64 = 600_000;

/// What the program is doing, from its conversation file, handed to `f` as it stands (nothing is copied out of the
/// cache). None: no reader for this program, or no such file.
pub fn activity<R>(kind: &str, file: &Path, f: impl FnOnce(&Activity) -> R) -> Option<R> {
    let step: fn(&mut Activity, &Value) = match kind { "claude" => step_claude, "codex" => step_codex, "pi" => step_pi, _ => return None };
    let size = std::fs::metadata(file).ok()?.len();
    let now = crate::clock::now();
    let mut seen = SEEN.lock().unwrap();
    seen.retain(|_, m| now - m.touched < FORGET_MS);
    let m = seen.entry(file.to_path_buf()).or_insert_with(|| Mark::tail_of(size, now));
    if size < m.pos { *m = Mark::tail_of(size, now); }
    m.touched = now;
    if size != m.len {
        let mut buf = vec![0u8; (size - m.pos) as usize];
        let read = std::fs::File::open(file).and_then(|mut f| { f.seek(SeekFrom::Start(m.pos))?; f.read_exact(&mut buf) });
        if read.is_err() { seen.remove(file); return None; }
        // Only whole lines count: what follows the last newline waits for the next look.
        if let Some(n) = if m.skip { buf.iter().position(|&b| b == b'\n').map(|i| i + 1) } else { Some(0) } {
            let mut rest = &buf[n..];
            m.skip = false;
            while let Some(i) = rest.iter().position(|&b| b == b'\n') {
                if let Ok(e) = serde_json::from_slice::<Value>(&rest[..i]) { step(&mut m.a, &e); }
                rest = &rest[i + 1..];
            }
            m.pos += (buf.len() - rest.len()) as u64;
        }
        m.len = size;
    }
    Some(f(&m.a))
}

/// The row's words for what it is doing, only when that is clear: a tool or command it is running, or has just run.
/// None for a question, a finished turn or anything else (the screen then says more).
pub fn line(a: &Activity) -> Option<String> {
    let (tool, d) = (a.tool.to_lowercase(), a.detail.as_str());
    let what = match tool.as_str() {
        _ if !matches!(a.doing, Doing::Tool | Doing::After) => return None,
        "bash" | "exec_command" | "shell" | "shell_command" => if d.is_empty() { "Running a command".into() } else { format!("Running `{d}`") },
        "edit" | "multiedit" | "write" | "notebookedit" | "apply_patch" => if d.is_empty() { "Editing files".into() } else { format!("Editing {d}") },
        "read" => if d.is_empty() { "Reading files".into() } else { format!("Reading {d}") },
        "grep" | "glob" => format!("Searching for {d}"),
        "agent" | "task" => format!("Running a subagent: {d}"),
        _ => format!("Using {}", a.tool),
    };
    Some(crate::text::cut(&if a.doing == Doing::After { format!("Done: {what}") } else { what }, 60))
}
