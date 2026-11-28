//! A task's events, read off the change to its record: the one way a task changes (store/tasks.rs `update_wait`)
//! marks the task before and hands the mark and the task after here, under the task's own lock. So an event is
//! written once whichever process made the change, and the tokens are the counters' growth since the last write
//! (limits/spent.rs, digest/run.rs): a counter read twice adds nothing, one that began again adds only its new part.
use super::event;
use crate::json::*;
use std::hash::{DefaultHasher, Hash, Hasher};

pub const KEYS: [&str; 5] = ["input", "cacheWrite", "cacheRead", "output", "requests"];
const DIGEST: [&str; 5] = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens", "calls"];
type Count = [f64; 5];

/// What a task was before a change, as much of it as its events are read from.
pub struct Mark { pub stage: String, reviews: usize, approved: bool, merged: bool, files: Vec<(u64, Count)>, digest: Count }
fn hash(k: &str) -> u64 { let mut h = DefaultHasher::new(); k.hash(&mut h); h.finish() }
pub fn count(v: &Value, keys: &[&str; 5]) -> Count { keys.map(|k| v.f(k)) }
fn files(t: &Obj) -> impl Iterator<Item = (&String, &Value)> { t.at("spent").o("files").into_iter().flatten() }
pub fn mark(t: &Obj) -> Mark {
    Mark { stage: t.t("stage"), reviews: t.arr("reviews").len(), approved: t.at("mergeIntent").is_object(), merged: t.b("mergedAt"),
        files: files(t).map(|(k, f)| (hash(k), count(f.at("metrics"), &KEYS))).collect(), digest: count(t.at("digestUsage"), &DIGEST) }
}
/// The tokens used since `was`, by kind; None when nothing grew.
pub fn grown(now: Count, was: Count) -> Option<Value> {
    let d: Vec<f64> = now.iter().zip(was).map(|(n, w)| (n - w).max(0.0)).collect();
    d.iter().any(|x| *x > 0.0).then(|| Value::Object(KEYS.iter().zip(d).map(|(k, x)| (k.to_string(), json!(x))).collect()))
}
fn used(t: &Obj, role: &str, model: &str, usage: Value) -> Value {
    let mut f = json!({ "role": if role.is_empty() { "unknown" } else { role }, "usage": usage }); // a counter from before roles were kept
    if !model.is_empty() { f["model"] = json!(model); }
    event("usage.observed", Some(t), f)
}
fn worker(t: &Obj, kind: &str, more: Value) -> Value {
    let mut f = json!({ "role": "worker" });
    if t.b("model") { f["model"] = t.at("model").clone(); }
    if let Value::Object(m) = more { for (k, v) in m { f[k] = v; } }
    event(kind, Some(t), f)
}
/// Where a check that ended went: on means it passed, back to the agent or wrong that it did not.
fn check_outcome(to: &str) -> Value {
    match to { "pushing" | "reviewing" | "reviewneeds" | "approval" | "merging" | "done" | "pick" => json!("pass"), "working" | "failed" => json!("fail"), _ => Value::Null }
}
/// The events of the change from `was` to `t`, oldest first.
pub fn changes(was: &Mark, t: &Obj) -> Vec<Value> {
    let mut out = vec![];
    let to = t.s("stage");
    if to != was.stage {
        let from = was.stage.as_str();
        out.push(event("task.state_changed", Some(t), json!({ "from": from, "to": to })));
        if from == "todo" { out.push(event("task.delegated", Some(t), json!({ "role": "board" }))); }
        if from == "working" { out.push(worker(t, "agent.turn_ended", json!({}))); }
        if from == "checking" { out.push(event("check.completed", Some(t), json!({ "role": "board", "outcome": check_outcome(to) }))); }
        if to == "working" { out.push(worker(t, "agent.started", json!({}))); }
    }
    for r in t.arr("reviews").iter().skip(was.reviews) {
        let outcome = if r.b("error") { "error" } else if r.at("pass") == &json!(true) || r.at("recommend") == &json!(true) { "pass" } else { "fail" };
        out.push(event("review.completed", Some(t), json!({ "role": "reviewer", "round": r.at("round"), "outcome": outcome })));
    }
    if !was.approved && t.at("mergeIntent").is_object() { out.push(event("human.approved", Some(t), json!({ "role": if t.at("mergeIntent").b("auto") { "board" } else { "human" } }))); }
    if !was.merged && t.b("mergedAt") { out.push(event("task.merged", Some(t), json!({}))); }
    for (k, f) in files(t) {
        let h = hash(k);
        let before = was.files.iter().find(|(x, _)| *x == h).map(|(_, c)| *c).unwrap_or_default();
        if let Some(u) = grown(count(f.at("metrics"), &KEYS), before) { out.push(used(t, f.s("role"), f.s("model"), u)); }
    }
    if let Some(u) = grown(count(t.at("digestUsage"), &DIGEST), was.digest) { out.push(used(t, "summarizer", "", u)); }
    out
}
