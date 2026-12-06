//! The context block as what changed since the Coordinator last had one (`coordinator.contextMode` delta). Each part (a
//! task's projection, the memory, the budget) has a revision, a hash of what it holds. The cursor is the revisions the
//! Coordinator was last handed, kept in its state; it moves only when the delivery is confirmed (`delivered`), so a retry
//! rebuilds the same block. A full block goes when the cursor is lost: none yet, another conversation, its context
//! shrunk (a compaction) or the Coordinator asked (`resync`), and after `MAX_DELTAS` deltas in a row as a safety net.
use super::super::{co::Co, state::change};
use crate::journal::context::hash;
use crate::json::*;
/// Deltas in a row before a full block, whatever else is known.
const MAX_DELTAS: i64 = 25;
/// Its observed context shrinking by more than a third since the cursor moved: a compaction, or a conversation begun anew.
const SHRUNK: f64 = 2.0 / 3.0;
/// The parts of a message that are not tasks: they are named by their key, as a task is by its id.
const PARTS: [&str; 2] = ["memory", "sharedBudget"];
fn rev(v: &Value) -> String { hash(&v.to_string())[..12].into() }

/// What the Coordinator's rules say of a delta block, when it is on (rules.rs).
pub fn rule(co: &Co) -> String {
    if super::mode(co) != "delta" { return String::new(); }
    format!(" A block with `revs` (the revision of each of its parts: tasks by id, memory, sharedBudget) holds the body only of the parts that changed since the last block you were handed: a part in `revs` and not in the block is as in the latest earlier block that had it with that revision. `full: true` means every part is there; `cleared` names parts that are gone. If an earlier block you need is not in your conversation (compacted, restarted), run board coordinator resync{}: the next message carries everything. Never ask the human for it.", co.flag())
}
/// Turn the model's view `ctx` into the block to send: the revisions of all its parts, and only the parts that differ
/// from the cursor in full. What is not in `ctx` any more and was before is named in `cleared`. What is handed is kept in
/// the state as `ctxNext` until `delivered` makes it the cursor. `tokens`: the context size observed for this conversation.
pub fn apply(co: &Co, ctx: &mut Value, tokens: f64) {
    let request = ctx.t("requestId");
    let mut revs = Obj::new();
    for t in ctx.arr("tasks") { revs.insert(t.t("id"), json!(rev(t))); }
    for k in PARTS { if ctx.at(k).is_object() { revs.insert(k.into(), json!(rev(ctx.at(k)))); } }
    let _ = change(co, |c| {
        let (session, seen) = (c.t("session"), c.at("ctxCursor"));
        let known = !session.is_empty() && seen.s("session") == session && seen.i("deltas") < MAX_DELTAS && tokens >= seen.f("tokens") * SHRUNK;
        let was = if known { seen.o("parts").cloned().unwrap_or_default() } else { Obj::new() };
        let cleared: Vec<&str> = PARTS.into_iter().filter(|k| was.contains_key(*k) && !revs.contains_key(*k)).collect();
        let o = ctx.as_object_mut().unwrap();
        for k in PARTS { if was.get(k) == revs.get(k) { o.remove(k); } }
        if let Some(tasks) = o.get_mut("tasks").and_then(Value::as_array_mut) { tasks.retain(|t| was.get(t.s("id")) != revs.get(t.s("id"))); }
        if o.get("tasks").is_some_and(|t| t.as_array().is_some_and(Vec::is_empty)) { o.remove("tasks"); }
        let mut next = was;
        for k in &cleared { next.remove(*k); }
        next.extend(revs.clone());
        let next = Value::Object(next);
        let revision = rev(&next);
        if known { o.insert("since".into(), seen.at("rev").clone()); o.insert("resync".into(), json!(format!("coordinator resync{}", co.flag()))); } else { o.insert("full".into(), json!(true)); }
        if !cleared.is_empty() { o.insert("cleared".into(), json!(cleared)); }
        o.insert("revision".into(), json!(revision));
        o.insert("revs".into(), Value::Object(std::mem::take(&mut revs)));
        let deltas = if known { seen.i("deltas") + 1 } else { 0 };
        c.put("ctxNext", json!({ "request": request, "session": session, "rev": revision, "tokens": tokens, "deltas": deltas, "parts": next }));
        true
    });
}
/// The block of request `id` was handed over and confirmed: it is what the Coordinator has now. Another request's is not.
pub fn delivered(co: &Co, id: &str) {
    let _ = change(co, |c| {
        if c.at("ctxNext").s("request") != id { return false; }
        if let Some(n) = c.remove("ctxNext") { c.put("ctxCursor", n); }
        true
    });
}
/// The Coordinator asks for everything again: the next block is full.
pub fn resync(co: &Co) -> crate::err::Res<()> { change(co, |c| c.remove("ctxCursor").is_some() | c.remove("ctxNext").is_some()).map(|_| ()) }
