//! What the agent's own saved conversation says it is doing, as the Watcher's first source: when it is clear (a tool
//! or command running or just done), the row's line is made from it and no model call is needed for the line. The
//! screen Watcher looks only when it is not clear. The state itself (asking you, finished) is never decided here.
use super::{still, turn_of, Seen};
use crate::agents::activity::{activity, line};
use crate::json::*;
use crate::state::began;
use crate::status_kept::TRANSCRIPT;
use crate::store::tasks::{update, Change};
use std::path::PathBuf;

/// Where a task's conversation is kept, found for one turn. A file that was not found, or is gone, is looked for again
/// after `RETRY_MS`, not on every tick: it is a walk through a program's folders.
pub struct Convo { turn: String, kind: String, file: Option<PathBuf>, at: i64 }
const RETRY_MS: i64 = 30_000;

/// The line and the time (ms) of what the agent is doing, from its conversation, if that is clear and from this run.
pub(super) fn read(w: &mut Seen, t: &Obj, role: &str, now: i64) -> Option<(String, i64)> {
    let turn = turn_of(t);
    if w.convo.as_ref().is_none_or(|c| c.turn != turn || (c.file.is_none() && now - c.at >= RETRY_MS)) {
        let (kind, file) = crate::turn::conversation_file(t, role);
        w.convo = Some(Convo { turn, kind, file, at: now });
    }
    let c = w.convo.as_mut()?;
    let began = began(t, role);
    let seen = c.file.as_deref().and_then(|f| activity(&c.kind, f, |a| if a.at >= began { line(a).map(|said| (said, a.at)) } else { None }));
    if seen.is_none() && c.file.as_ref().is_some_and(|f| !f.exists()) { c.file = None; c.at = now; } // gone: looked for again later
    seen.flatten()
}
/// Puts that line on the task as seen in its conversation, keeping the Watcher's percent. No write when it is the
/// line the task already has, and none for a task that moved on.
pub(super) fn keep(t: &Obj, role: &str, said: &str, at: i64) {
    let w = t.at("watch");
    if w.s("role") == role && w.s("from") == TRANSCRIPT && w.s("msg") == said && w.i("at") == at { return; }
    let (stage, turn) = (t.s("stage"), turn_of(t));
    let _ = update(t.s("id"), |c| {
        if !still(c, stage, &turn) { return Ok(Change::Keep); }
        let w = c.obj_mut("watch");
        if w.s("role") != role { w.clear(); } // the other role's guess is not this one's
        w.put("role", role); w.put("msg", said); w.put("from", TRANSCRIPT); w.put("at", at);
        Ok(Change::Write)
    });
}
