//! The context the board composes for an agent and what it hands over, measured per category (docs/metrics.md), with
//! `board.journalContext` on: one `context.composed` event for what was put together (a part each: its category, its
//! bytes, its estimated tokens and a hash of its text, never the text), one `context.delivered` for what was handed
//! on, and the report that sets them per category and per role beside the provider's own count.
use super::{event, on};
use crate::json::*;
use std::collections::{BTreeMap, HashSet};

/// A file the agent reads itself: composed, never handed over.
const READ_BY_AGENT: &str = "rules_file";

/// Whether this is measured now; the callers that would build text only to measure it ask first.
pub fn enabled() -> bool { on() && crate::store::settings::lookup::setting("board.journalContext", None) == json!(true) }
/// The estimate: a token is at most 4 bytes, so this errs on the high side. The provider's count is the true one.
fn tokens(bytes: usize) -> usize { bytes.div_ceil(4) }
/// A hash of a text, in hex: what the journal keeps of it instead of the text, and what a context revision is made of.
pub fn hash(text: &str) -> String { sha1_smol::Sha1::from(text).digest().to_string() }

/// What was put together for `role` (on `task`), in parts: (category, text). A category may come in several parts.
pub fn composed(role: &str, task: Option<&Obj>, parts: &[(&str, &str)]) {
    if !enabled() { return; }
    let parts: Vec<Value> = parts.iter().filter(|(_, t)| !t.is_empty()).map(|(c, t)| json!({ "category": c, "bytes": t.len(), "tokens": tokens(t.len()), "hash": hash(t) })).collect();
    if parts.is_empty() { return; }
    let (bytes, toks) = (parts.iter().map(|p| p.i("bytes")).sum::<i64>(), parts.iter().map(|p| p.i("tokens")).sum::<i64>());
    super::write(&[event("context.composed", task, json!({ "role": role, "parts": parts, "bytes": bytes, "tokens": toks }))]);
}
/// `text` returned as it is, after measuring it as one part: the builders that end in one text end in this.
pub fn measured(role: &str, task: Option<&Obj>, category: &str, text: String) -> String { composed(role, task, &[(category, &text)]); text }
/// A helper call that is built and run at once (the Watcher's, the summarizer's): its whole prompt, composed and handed.
pub fn sent(role: &str, task: Option<&Obj>, category: &str, text: &str) { composed(role, task, &[(category, text)]); delivered(role, task, text); }
/// What was really handed to the agent.
pub fn delivered(role: &str, task: Option<&Obj>, text: &str) {
    if !enabled() { return; }
    super::write(&[event("context.delivered", task, json!({ "role": role, "bytes": text.len(), "tokens": tokens(text.len()), "hash": hash(text) }))]);
}

#[derive(Default)]
struct Role { composed: [i64; 3], handed: [i64; 2], delivered: [i64; 3], cats: BTreeMap<String, [i64; 3]> }
fn plus(a: &mut [i64; 3], b: [i64; 3]) { for (x, y) in a.iter_mut().zip(b) { *x += y; } }
fn block(c: [i64; 3]) -> Value { json!({ "events": c[0], "bytes": c[1], "tokens": c[2] }) }
/// The `context` block of the metrics report over `events`: per category what was composed, per role what was composed
/// against what was delivered (`composedNotDelivered` is what the composing exceeds the handing over by, a floor: the
/// glue between parts only adds to a delivery) and, beside it, the provider's own input for that role, never added.
/// An event counted twice counts once. Null when nothing was measured.
pub fn report(events: &[&Value]) -> Value {
    let (mut seen, mut roles) = (HashSet::new(), BTreeMap::<String, Role>::new());
    let mut provider = BTreeMap::<&str, f64>::new();
    for e in events {
        if !seen.insert(e.s("eventId")) { continue; }
        match e.s("eventType") {
            "context.composed" => {
                let r = roles.entry(e.t("role")).or_default();
                r.composed[0] += 1;
                for p in e.arr("parts") {
                    let (b, t) = (p.i("bytes"), p.i("tokens"));
                    plus(r.cats.entry(p.t("category")).or_default(), [1, b, t]);
                    r.composed[1] += b; r.composed[2] += t;
                    if p.s("category") != READ_BY_AGENT { r.handed[0] += b; r.handed[1] += t; }
                }
            }
            "context.delivered" => plus(&mut roles.entry(e.t("role")).or_default().delivered, [1, e.i("bytes"), e.i("tokens")]),
            "usage.observed" => *provider.entry(e.s("role")).or_default() += ["input", "cacheWrite", "cacheRead"].iter().map(|k| e.at("usage").f(k)).sum::<f64>(),
            _ => {}
        }
    }
    if roles.is_empty() { return Value::Null; }
    let (mut all, row) = (BTreeMap::<&String, [i64; 3]>::new(), |c: &[i64; 3]| json!({ "parts": c[0], "bytes": c[1], "tokens": c[2] }));
    for r in roles.values() { for (k, c) in &r.cats { plus(all.entry(k).or_default(), *c); } }
    json!({
        "categories": all.iter().map(|(k, c)| ((*k).clone(), row(c))).collect::<Obj>(),
        "roles": roles.iter().map(|(k, r)| { let p = provider.get(k.as_str()).copied();
            (k.clone(), json!({ "categories": r.cats.iter().map(|(k, c)| (k.clone(), row(c))).collect::<Obj>(), "composed": block(r.composed), "delivered": block(r.delivered),
                "composedNotDelivered": { "bytes": (r.handed[0] - r.delivered[1]).max(0), "tokens": (r.handed[1] - r.delivered[2]).max(0) }, "providerInputTokens": p })) }).collect::<Obj>() })
}
/// The lines a person reads, none when nothing was measured.
pub fn say(c: &Value) -> Vec<String> {
    if !c.is_object() { return vec![]; }
    let mut l = vec!["Context composed (estimated tokens: bytes / 4; the provider's input, when it reported one, is its own figure):".to_string()];
    for (k, v) in c.at("categories").as_object().into_iter().flatten() { l.push(format!("  {k:<14} {:>5} parts {:>9} bytes {:>8} tokens", v.i("parts"), v.i("bytes"), v.i("tokens"))); }
    for (k, r) in c.at("roles").as_object().into_iter().flatten() {
        let p = if r.at("providerInputTokens").is_null() { "-".to_string() } else { crate::store::settings::values::tokens_say(r.f("providerInputTokens")) };
        l.push(format!("  {k:<14} composed {} ({} tokens), delivered {} ({} tokens), provider input {p}", r.at("composed").i("events"), r.at("composed").i("tokens"), r.at("delivered").i("events"), r.at("delivered").i("tokens")));
    }
    l
}
