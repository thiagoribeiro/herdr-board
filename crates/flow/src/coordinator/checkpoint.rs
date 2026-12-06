//! The Coordinator's checkpoint, by hand (`coordinator checkpoint`) or adaptive (`coordinator.checkpoint`): a fresh
//! conversation on the same program, model and effort, with its memory, queued requests and history kept. Adaptive: when
//! the context measured for this conversation passes a share of `coordinator.contextBudget`, the board does it itself,
//! between two turns, once the memory is newer than the last request. No model is asked; the memory is the Coordinator's.
use super::{co::Co, context::setting, requests, state::{change, get}};
use crate::err::{Error, Res};
use crate::json::*;
/// The share of the budget at which an adaptive checkpoint is due (and the hint to save memory is given).
const SHARE: f64 = 0.8;
/// Requests that must pass after a checkpoint before the board does another: a budget that is always passed cannot loop.
const SINCE: f64 = 3.0;
/// Below this limit (tokens) a fresh conversation is already about as big as the limit: the board only gives the hint.
const FLOOR: f64 = 40_000.0;
fn adaptive(co: &Co) -> bool { setting(co, "coordinator.checkpoint").is_some_and(|v| text(&v) == "adaptive") }
/// The context size from which a checkpoint is due: the budget, or its share when `adaptive`. 0: none (`none`).
fn limit(co: &Co, adaptive: bool) -> f64 {
    let budget = setting(co, "coordinator.contextBudget").map(|v| crate::store::settings::values::tokens_of(&text(&v))).unwrap_or(0) as f64;
    if adaptive { budget * SHARE } else { budget }
}
/// The observed context of this very conversation is over `limit`.
fn passed(limit: f64, c: &Obj) -> bool { limit > 0.0 && c.b("contextSession") && c.s("contextSession") == c.s("session") && c.f("contextTokens") > limit }
/// The observed context of this very conversation is over the limit.
pub fn over(co: &Co, c: &Obj) -> bool { passed(limit(co, adaptive(co)), c) }
/// What the Coordinator's rules say of the checkpoint (rules.rs): the same words as ever, unless the board does it.
pub fn rule(co: &Co) -> String {
    let me = co.flag();
    if adaptive(co) { " When checkpointSuggested is true, finish the current request and save all unresolved context in memory; do not run coordinator checkpoint yourself: the board starts a fresh conversation on the same model/effort, keeping history and pending requests, before the next request once memory is newer than your last one. Never leave unresolved context out of memory.".into() }
    else { format!(" When checkpointSuggested is true, finish the current request and save all unresolved context, then run board coordinator checkpoint{me} last at a natural boundary; it starts a fresh conversation on the same model/effort and keeps history and pending requests. State the result before replacing the conversation. Never checkpoint with unresolved context absent from memory.") }
}
/// What must outlive the conversation is saved: memory, and newer than the last request.
fn saved(c: &Obj) -> Res<()> {
    if !c.at("memory").is_object() { crate::fail!("Save durable memory before checkpointing; conversation history is kept"); }
    if c.at("memory").i("at") < c.i("sentAt") { crate::fail!("Refresh durable memory after the latest request before checkpointing"); }
    Ok(())
}
/// Too small a budget for a checkpoint to help: said once, in the journal; the hint stays.
fn note_small(co: &Co, limit: f64) {
    let mut first = false;
    let saved = change(co, |c| {
        if c.b("checkpointSkipNoted") { return false; }
        c.put("checkpointSkipNoted", true);
        first = true;
        true
    });
    if saved.is_ok() && first {
        let budget = (limit / SHARE).round() as u64;
        crate::journal::write(&[crate::journal::event("coordinator.checkpoint.skipped", None, json!({ "budget": budget, "floor": FLOOR, "repo": co.repo() }))]);
    }
}
/// An adaptive checkpoint is due before the next request: at rest (no turn running), over the limit, everything to keep
/// saved, a limit that can help, and `SINCE` requests after the last checkpoint.
pub fn due(co: &Co, c: &Obj, at_rest: bool) -> bool {
    // The pump checked `want` before counting usage. Check the updated state too.
    if !at_rest || c.b("want") || !adaptive(co) { return false; }
    let limit = limit(co, true);
    if !passed(limit, c) || saved(c).is_err() || c.o("run").is_none() { return false; }
    // Older history lacks the count, and availability handovers use `requests` for a list.
    let last = c.arr("checkpoints").iter().rev().find_map(|e| e.at("requests").as_f64());
    if last.is_some_and(|n| c.at("usage").f("requests") - n < SINCE) { return false; }
    if limit < FLOOR {
        if !c.b("checkpointSkipNoted") { note_small(co, limit); }
        return false;
    }
    true
}
/// Start the fresh conversation. `by`: who asked, kept in its history entry.
pub fn run(co: &Co, by: &str) -> Res<()> {
    let c = get(co).ok_or_else(|| Error::from("No coordinator to checkpoint"))?;
    saved(&c)?;
    let mut run = c.o("run").cloned().ok_or_else(|| Error::from("No running coordinator to checkpoint"))?;
    if c.b("observedModel") { run.put("model", c.at("observedModel").clone()); }
    change(co, |c| { let mut h = c.arr("checkpoints").to_vec(); h.push(json!({ "session": c.at("session"), "run": c.at("run"), "at": crate::clock::now(), "last": c.at("last"), "by": by, "tokens": c.at("contextTokens"), "requests": c.at("usage").f("requests") })); c.put("checkpoints", h); true })?;
    requests::fresh(Some(run), co).map(|_| ())
}
