//! A working task's line while the Watcher has written none for this run: the last sentence it wrote, kept and said
//! with its age, or "Just started". Every new run drops the Watcher's guess, and its first look takes about a minute.
//! Until then the row says what the agent was last seen doing, with how long ago that was ("12m ago: Running the
//! check"), so an old sentence is never read as a new one. Never a bare "…".
use crate::json::*;
use crate::shown::words::age;
use crate::store::settings::lookup::setting;

/// How long a run with no sentence yet counts as just started: three looks of the Watcher at its usual pace.
pub const JUST_MS: i64 = 3 * 60000;
/// Whether the line is the board's own plain word (the Watcher is off): the row leaves it out.
pub fn quiet_plain(t: &Obj, role: &str) -> bool { !(role == "agent" && !t.at("lastLine").s("msg").is_empty()) && setting("watcher.agent", None) == json!("none") }
pub fn quiet_line(t: &Obj, role: &str, from: i64, now: i64) -> String {
    let kept = if role == "agent" { t.at("lastLine") } else { &NULL };
    if !kept.s("msg").is_empty() { return format!("{}: {}", if kept.b("at") { format!("{} ago", age(now - kept.i("at"))) } else { "Earlier".into() }, kept.s("msg")); }
    if quiet_plain(t, role) { return if role == "reviewer" { "Under review" } else { "Working" }.into(); }
    if from != 0 && now - from >= JUST_MS { return "No status yet".into(); }
    if role == "reviewer" { "Review just started" } else { "Just started" }.into()
}
/// What a working task's line was made from (`watch.from`): the agent's own conversation, or the Watcher's look at the screen.
pub const TRANSCRIPT: &str = "transcript";
pub const WATCHER: &str = "watcher";
/// Where a working task's line came from and when: (`TRANSCRIPT` or `WATCHER`, how that is said in words, ms). None
/// when nothing was seen in this role's run.
pub fn seen_of(t: &Obj) -> Option<(&'static str, &'static str, i64)> {
    let w = t.at("watch");
    if t.s("state") != "working" || w.s("role") != crate::state::role_of(t) || !w.b("msg") { return None; }
    let at = w.i("at");
    Some(if w.s("from") == TRANSCRIPT { (TRANSCRIPT, "in its conversation", at) } else { (WATCHER, "Watcher's guess", at) })
}
