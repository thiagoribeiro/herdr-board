//! Per-message context captured at enqueue, carried inline and hidden from chat. Task results stay separate from live state.
use super::{co::Co, state::{get, change}};
use crate::json::*;
use crate::store::tasks::{find, list, ListOpts};
pub const OPEN: &str = "\n\n<herdr-cooker-context>\n";
pub const CLOSE: &str = "\n</herdr-cooker-context>";
const OLD_OPEN: &str = "\n\n<herdr-board-context>\n";
const OLD_CLOSE: &str = "\n</herdr-board-context>";
/// Resolve only explicit identifiers and the selected task. Never guess a task from a common word in its title.
pub fn relevant(text: &str, selected: &str) -> Vec<Obj> {
    let mut ids = vec![];
    if !selected.is_empty() { ids.push(selected.to_string()); }
    for word in text.split_whitespace().map(|s| s.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '/' && c != ':')) {
        if (word.contains('/') || word.contains('-')) && word.chars().last().is_some_and(|c| c.is_ascii_digit()) {
            if let Ok(t) = find(word) { if !ids.contains(&t.t("id")) { ids.push(t.t("id")); } }
        }
    }
    ids.iter().filter_map(|id| find(id).ok()).collect()
}
pub fn capture(where_: &Value, text: &str, sender: &Value) -> Value {
    json!({ "capturedAt": crate::clock::now(), "repo": where_.at("repo"), "root": where_.at("root"),
        "selectedTask": where_.at("task"), "delegate": where_.at("delegate"), "sender": sender,
        "tasks": relevant(text, where_.s("task")).iter().map(crate::task_status::snapshot).collect::<Vec<_>>() })
}
/// The words of `message` with its head (the intro or news, rules_news.rs) and its context block; each part is measured.
pub fn wrap(co: &Co, message: &Value, head: Option<String>) -> String {
    use crate::store::settings::{coord::Coord, lookup::{lookup, Scope}, places::yours};
    let (said, rules) = (message.s("text"), head.as_deref().unwrap_or(""));
    let words = super::rules_news::with_head(head.as_deref(), said, message.b("autopilot"));
    let measure = |ctx: &Value| if crate::journal::context::enabled() {
        let part = |k: &str| if ctx.at(k).is_null() { String::new() } else { ctx[k].to_string() };
        crate::journal::context::composed("coordinator", None, &[("rules", rules), ("user", said), ("snapshot", &part("tasks")), ("memory", &part("memory")), ("budget", &part("sharedBudget"))]);
    };
    let setting = |name: &str| lookup(name, &Scope::coord(Coord::of(&co.settings_key())), &yours());
    if setting("coordinator.context").is_ok_and(|f| f.value == json!(false)) { measure(&Value::Null); return words; }
    let mut ctx = if message.at("context").is_object() { message.at("context").clone() } else { capture(message.at("where"), message.s("said"), message.at("sender")) };
    ctx["requestId"] = message.at("id").clone();
    let budget = crate::budget::view::snapshot(&crate::budget::admission::coordinator_owner(co), co.repo().unwrap_or(""));
    if budget.is_object() { ctx["sharedBudget"] = budget; }
    if let Some(c) = get(co) {
        if c.at("memory").is_object() { ctx["memory"] = c.at("memory").clone(); }
        let current = c.b("contextSession") && c.s("contextSession") == c.s("session");
        ctx["contextTokens"] = if current { c.at("contextTokens").clone() } else { Value::Null };
        let budget = setting("coordinator.contextBudget").ok().map(|f| crate::store::settings::values::tokens_of(&text(&f.value))).unwrap_or(0);
        ctx["checkpointSuggested"] = json!(current && budget > 0 && c.f("contextTokens") > budget as f64);
    }
    if setting("coordinator.contextMode").is_ok_and(|f| f.value == json!("minimal")) { minimal(&mut ctx); }
    else if ctx.to_string().len() > 48000 {
        if let Some(tasks) = ctx["tasks"].as_array_mut() { for task in tasks { if task.b("summary") { task["summaryAvailable"] = json!(true); task.as_object_mut().unwrap().remove("summary"); } } }
        ctx["detailsAvailable"] = json!("Use status/summary for selected ids; original requirements are in details");
    }
    measure(&ctx);
    format!("{words}{OPEN}{ctx}{CLOSE}")
}
/// Bytes the task snapshots may take in the model's context; a conservative bound for tokens (a token is never under a byte).
const TASKS_BYTES: usize = 24000;
/// What a task keeps when the budget is spent: who it is, where it stands and whether its agent is reachable.
const IDENTITY: [&str; 6] = ["id", "title", "stage", "state", "owner", "availability"];
/// The context for the model (`coordinator.contextMode` minimal): the tasks as `task_status::projection`, of what the
/// board shows of them now (the captured snapshots come from saved tasks, which know nothing of their agents), nothing
/// that changes by itself between two messages, the memory's content and the budget as they are. The selected task is
/// whole; the others stay whole while they fit `TASKS_BYTES`, then shrink to `IDENTITY`: none is dropped, no text is cut.
fn minimal(ctx: &mut Value) {
    let selected = ctx.t("selectedTask");
    let o = ctx.as_object_mut().unwrap();
    for k in ["capturedAt", "contextTokens"] { o.remove(k); }
    if let Some(m) = o.get_mut("memory") { let content = m["content"].take(); if content.is_object() { *m = content; } }
    if let Some(b) = o.get_mut("sharedBudget").and_then(Value::as_object_mut) { b.remove("observedAt"); }
    let Some(tasks) = o.get_mut("tasks").and_then(Value::as_array_mut) else { return };
    let ids: Vec<String> = tasks.iter().map(|t| t.t("id")).collect();
    if !ids.is_empty() { if let Ok(live) = crate::task_status::status(&ids, true, "") { *tasks = live; } }
    let (mut used, mut over) = (0, false);
    for t in tasks {
        let chosen = t.s("id") == selected;
        let mut p = crate::task_status::projection(t, chosen);
        let mut size = p.to_string().len();
        over |= !chosen && used + size > TASKS_BYTES;
        if over { p.as_object_mut().unwrap().retain(|k, _| IDENTITY.contains(&k.as_str())); size = p.to_string().len(); }
        used += size;
        *t = p;
    }
}
/// The human's words without the context block: this version's, or one an older version (herdr-board) attached.
pub fn bare(s: &str) -> String {
    for (open, close) in [(OPEN, CLOSE), (OLD_OPEN, OLD_CLOSE)] {
        if s.ends_with(close) { if let Some(i) = s.rfind(open) { return s[..i].to_string(); } }
    }
    s.into()
}
/// Durable decisions supplied explicitly by the coordinator, not inferred by a helper. Originals and sessions remain intact.
pub fn remember(co: &Co, v: &Value) -> crate::err::Res<Obj> {
    if !v.is_object() || v.to_string().len() > 12000 { crate::fail!("Memory must be a JSON object of at most 12 KB; keep decisions, constraints and open questions, not logs"); }
    for k in ["decisions", "constraints", "questions"] {
        if !v.at(k).is_array() || v.arr(k).iter().any(|x| !x.is_string()) { crate::fail!("Memory needs string arrays: decisions, constraints, questions"); }
    }
    change(co, |c| { c.put("memory", json!({ "at": crate::clock::now(), "content": v })); true })
}
/// A compact fresh view for questions about a project; never starts a task or an agent.
pub fn project(repo: &str) -> Value {
    Value::Array(list(ListOpts::default()).iter().filter(|t| t.s("repo") == repo && t.s("stage") != "done").map(crate::task_status::snapshot).collect())
}
