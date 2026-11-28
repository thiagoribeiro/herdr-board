//! What the agent's own saved conversation says it is doing, as the Watcher's first source: when it is clear (a tool
//! or command running or just done), the row's line is made from it and no model call is needed for the line. The
//! screen Watcher looks only when it is not clear. The state itself (asking you, finished) is never decided here.
use super::{turn_of, watcher_off, Seen};
use crate::agents::activity::{activity, line};
use crate::json::*;
use crate::state::began;
use crate::store::tasks::{update, Change};

/// The line and the time (ms) of what the agent is doing, from its conversation, if that is clear and from this run.
pub(super) fn read(w: &mut Seen, t: &Obj, role: &str) -> Option<(String, i64)> {
    // The file is looked for once per run (`turn_of`), not on every tick: a walk through a program's folders.
    let turn = turn_of(t);
    if w.file.as_ref().is_none_or(|f| f.0 != turn || !f.2.exists()) {
        let (kind, file) = crate::turn::conversation_file(t, role);
        w.file = file.map(|f| (turn, kind, f));
    }
    let (_, kind, file) = w.file.as_ref()?;
    let began = began(t, role);
    activity(kind, file, |a| if a.at >= began { line(a).map(|said| (said, a.at)) } else { None })?
}
/// Puts that line on the task as seen in its conversation, keeping the Watcher's percent. No write when it is the
/// line the task already has, and none for a task that moved on (the same guard as the Watcher's answer).
pub(super) fn keep(t: &Obj, role: &str, said: &str, at: i64) {
    let w = t.at("watch");
    if w.s("role") == role && w.s("from") == "transcript" && w.s("msg") == said && w.i("at") == at { return; }
    let (stage, turn) = (t.s("stage"), turn_of(t));
    let _ = update(t.s("id"), |c| {
        if c.s("stage") != stage || turn_of(c) != turn || watcher_off() { return Ok(Change::Keep); }
        let w = c.obj_mut("watch");
        if w.s("role") != role { w.clear(); } // the other role's guess is not this one's
        w.put("role", role); w.put("msg", said); w.put("from", "transcript"); w.put("at", at);
        Ok(Change::Write)
    });
}
