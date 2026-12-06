//! `summary.reuse`: evidence that comes back is served from the task's earlier summaries, with no helper call.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::cell::Cell;
use sw::json::*;
use sw::store::tasks::patch;

fn body() -> Value { json!({ "result": "Agent reports the change is implemented", "changes": ["Adjusted validation"], "verified": ["Check passed"], "limitations": ["No browser check"], "questions": [], "observed": [] }) }

#[test]
fn summary_reuse_serves_evidence_that_comes_back_without_a_helper_call_and_keeps_three() {
    for (reuse, calls_at_the_end) in [(true, 2), (false, 3)] {
        let w = world_with(Opts { settings: json!({ "summary.agent": "claude/haiku", "summary.reuse": reuse }), ..Default::default() });
        let id = w.add("Validate input");
        patch(&id, |t| { t.put("stage", "done"); t.put("summary", "Implemented input validation. Check passed; no browser check."); t.put("prHead", "abc1234"); }).unwrap();
        let calls = Cell::new(0);
        let run = |_: sw::agents::adapter::OneShot, _: &[(&str, &str)], done: sw::digest::run::Done| { calls.set(calls.get() + 1); done(0, body().to_string(), String::new()); };
        let first = task(&id).t("summary");
        for text in [first.as_str(), "A different delivery: tests failed", first.as_str()] {
            sw::clock::advance(3_600_000);
            patch(&id, |t| t.put("summary", text)).unwrap();
            sw::digest::run::tick_with(&[task(&id)], &run);
            assert_eq!(sw::digest::cached(&task(&id)), body(), "reuse={reuse}");
        }
        assert_eq!(calls.get(), calls_at_the_end, "reuse={reuse}");
        assert_eq!(task(&id).at("digestPast").as_object().map_or(0, |p| p.len()), if reuse { 1 } else { 0 });
        if reuse { assert_eq!((task(&id).at("digest").s("by"), task(&id).at("digest").i("at")), ("reuse", sw::clock::now()), "a reused summary is current from the time it is reused"); }
    }
    // At most three earlier summaries are kept, the oldest first to go.
    let _w = world_with(Opts { settings: json!({ "summary.reuse": true }), ..Default::default() });
    let mut t = obj(json!({ "id": "x/1", "stage": "done" }));
    let mut keys = vec![];
    for n in 1..=5 {
        sw::clock::advance(1000);
        t.put("summary", format!("delivery {n}"));
        sw::digest::put(&mut t, json!({}));
        keys.push(sw::digest::key(&t));
    }
    let mut kept: Vec<String> = t.at("digestPast").as_object().unwrap().keys().cloned().collect(); kept.sort();
    let mut want = keys[1..4].to_vec(); want.sort();
    assert_eq!((kept, t.at("digest").s("key")), (want, keys[4].as_str()));
}
