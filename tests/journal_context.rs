//! The context journal (docs/metrics.md): with `board.journalContext` on, what is composed and what is handed over is
//! measured per category (bytes, estimated tokens, a hash), never as text; off, nothing is written; the report sets it
//! beside the provider's own tokens and never adds them.
use crate::common;
use common::*;
use serde_json::json;
use sw::journal::{self, context, metrics};
use sw::json::*;

fn on(v: bool) { sw::store::settings::change::set_value("board.journalContext", &json!(v), &sw::store::settings::lookup::Scope::you()).unwrap(); }
fn report() -> Value { let (events, _) = journal::read(); context::report(&events.iter().collect::<Vec<_>>()) }

#[test]
fn off_writes_nothing() {
    let _w = world();
    context::composed("worker", None, &[("task", "words")]);
    context::delivered("worker", None, "words");
    assert!(journal::read().0.is_empty());
    assert!(report().is_null(), "nothing measured is null, not 0");
}

#[test]
fn composed_and_delivered_are_measured_and_the_text_is_not_kept() {
    let _w = world(); on(true);
    context::composed("worker", None, &[("task", "secret-word is here"), ("task", "é"), ("plan", ""), ("rules", "abc")]);
    context::delivered("worker", None, "secret-word is here");
    let (events, _) = journal::read();
    let c = events.iter().find(|e| e.s("eventType") == "context.composed").unwrap();
    assert_eq!(c.arr("parts").len(), 3, "an empty part is not a part");
    assert_eq!((c.arr("parts")[0].i("bytes"), c.arr("parts")[0].i("tokens")), (19, 5));
    assert_eq!((c.arr("parts")[1].i("bytes"), c.arr("parts")[1].i("tokens")), (2, 1), "bytes, not characters");
    assert_eq!(c.arr("parts")[2].s("hash"), "a9993e364706816aba3e25717850c26c9cd0d89d", "the SHA-1 of the text");
    assert_eq!((c.i("bytes"), c.i("tokens")), (24, 7));
    assert!(!std::fs::read_to_string(journal::dir().join("events.jsonl")).unwrap().contains("secret-word"));
    let r = report();
    assert_eq!(r.at("categories").at("task").i("parts"), 2);
    assert_eq!(r.at("roles").at("worker").at("delivered").i("bytes"), 19);
    assert!(r.at("roles").at("watcher").is_null(), "a role with no event is null, not 0");
}

#[test]
fn composed_without_delivery_shows_and_a_file_the_agent_reads_does_not() {
    let _w = world(); on(true);
    context::composed("coordinator", None, &[("rules_file", "a file the agent reads itself, however long it is")]);
    context::composed("reviewer", None, &[("review", "twelve bytes")]);
    context::composed("worker", None, &[("task", "twelve bytes"), ("rules", "more")]);
    context::delivered("worker", None, "twelve bytes\n\nmore");
    let r = report();
    assert_eq!(r.at("roles").at("coordinator").at("composedNotDelivered").i("bytes"), 0);
    assert_eq!(r.at("roles").at("coordinator").at("composed").i("bytes"), 49);
    assert_eq!(r.at("roles").at("reviewer").at("composedNotDelivered").i("bytes"), 12);
    assert_eq!(r.at("roles").at("worker").at("composedNotDelivered").i("bytes"), 0);
}

#[test]
fn an_event_twice_counts_once_and_the_providers_tokens_stay_beside() {
    let _w = world(); on(true);
    context::composed("worker", None, &[("task", "twelve bytes")]);
    let (mut events, _) = journal::read();
    events.push(events[0].clone());
    events.push(journal::event("usage.observed", None, json!({ "role": "worker", "usage": { "input": 100, "cacheRead": 50, "cacheWrite": 10, "output": 7 } })));
    let r = context::report(&events.iter().collect::<Vec<_>>());
    assert_eq!(r.at("roles").at("worker").at("composed").i("events"), 1);
    assert_eq!(r.at("roles").at("worker").at("composed").i("tokens"), 3);
    assert_eq!(r.at("roles").at("worker").f("providerInputTokens"), 160.0);
    assert!(r.at("roles").at("worker").at("providerInputTokens").is_number());
}

#[test]
fn the_metrics_report_carries_it_beside_its_old_keys() {
    let w = world(); on(true);
    let id = w.add("One");
    context::composed("worker", Some(&task(&id)), &[("task", "twelve bytes")]);
    let r = metrics::report(0, "", "");
    for k in ["since", "events", "unreadLines", "tasks", "tasksWithTokens", "watcher", "roles", "context"] { assert!(r.has(k), "{k}"); }
    assert!(r.at("roles").at("worker").is_null(), "the context is not usage: no role row of its own");
    assert_eq!(r.at("context").at("categories").at("task").i("bytes"), 12);
    assert!(metrics::say(&r).contains("Context composed"));
    on(false);
    let (events, _) = journal::read();
    let n = events.len();
    context::composed("worker", None, &[("task", "more")]);
    assert_eq!(journal::read().0.len(), n);
}

#[test]
fn a_delegated_worker_composes_and_is_handed_its_first_prompt() {
    let w = world(); on(true);
    w.script(json!({ "worker": [step(1)] }));
    let id = w.add("Do it");
    delegate(&id);
    settle(&id);
    let r = report();
    let worker = r.at("roles").at("worker");
    assert!(worker.at("composed").i("events") >= 1 && worker.at("delivered").i("events") >= 1, "{r}");
    assert!(worker.at("delivered").i("bytes") >= worker.at("categories").at("task").i("bytes"));
}

#[test]
fn a_first_prompt_is_delivered_where_it_is_noted_sent_whether_typed_or_taken_from_the_queue() {
    let w = world(); on(true);
    let id = w.add("Queued");
    sw::submit::note_sent(&id, None, "later words", false);
    assert!(journal::read().0.iter().all(|e| e.s("eventType") != "context.delivered"), "only a first prompt is a delivery");
    sw::submit::note_sent(&id, None, "the first prompt", true);
    let (events, _) = journal::read();
    let d = events.iter().find(|e| e.s("eventType") == "context.delivered").unwrap();
    assert_eq!((d.s("taskId"), d.s("role"), d.i("bytes")), (id.as_str(), "worker", 16));
}
