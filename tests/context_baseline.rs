//! The baseline of the context the board composes (docs/agent-evaluation.md): one scenario per role through the real
//! builders, `board.journalContext` on, no agent and no model. It asserts only that every category is measured, never a
//! size, so text changed elsewhere never breaks it; with `CONTEXT_BASELINE_OUT=<file>` it also writes the figures there.
use crate::common;
use common::*;
use serde_json::json;
use sw::coordinator::{co::Co, context, rules_place};
use sw::finish::review_brief::{review_brief, Brief};
use sw::journal::{self, context as measured};
use sw::json::*;
use sw::store::tasks::patch;
use sw::watcher::prompt::{watcher_prompt, Look};

/// What every role's scenario must show: (role, its categories).
const EXPECTED: [(&str, &[&str]); 5] = [
    ("coordinator", &["rules", "user", "snapshot", "memory", "rules_file"]),
    ("worker", &["task", "handoff", "plan", "rules", "rules_file"]),
    ("reviewer", &["review"]),
    ("watcher", &["watcher"]),
    ("summarizer", &["digest"]),
];

#[test]
fn every_category_of_every_role_is_measured() {
    let w = world();
    sw::store::settings::change::set_value("board.journalContext", &json!(true), &sw::store::settings::lookup::Scope::you()).unwrap();
    let (earlier, id) = (w.add("Earlier work"), w.add("Build the thing"));
    patch(&id, |t| { t.put("description", "Make the thing, with its tests."); t.put("followUp", earlier.clone()); t.put("plan", json!({ "approvedAt": 1 })); }).unwrap();
    sw::plan::write_plan(&task(&id), "Step one: the file. Step two: its tests.").unwrap();
    let t = task(&id);
    // The Coordinator: a message about two tasks in mixed states, its memory, and its rules in their file.
    let co = Co::top(&w.socket);
    context::remember(&co, &json!({ "decisions": ["Keep the model"], "constraints": [], "questions": ["Which repo?"] })).unwrap();
    let message = json!({ "id": "m1", "text": format!("look at {earlier} and {id}"), "context": context::capture(&co, &json!({ "task": id }), &format!("{earlier} {id}"), &json!(null)) });
    context::wrap(&co, &message, Some("[Your standing rules are in the file: read it first.]".into()));
    rules_place::put_rules(&co, "claude", &sw::coordinator::rules::rules_of(&co, "/bin/board")).unwrap();
    // A worker's first prompt and its rules file, a reviewer's brief with earlier findings, the Watcher's and the summary's.
    sw::delegate::first_prompt(&t);
    let own = sw::delegate::launch::launch_extras(&t, "agent", "claude", 0, &sw::delegate::rules(&t), None).unwrap(); // a program with standing rules reads them from rules.md
    assert!(!own.rules.is_empty());
    let ch = sw::store::settings::lookup::work(Some(&t));
    let finding = json!({ "id": "f1", "subject": "A fault", "where": "a.rs", "proof": "it fails", "severity": "major" });
    review_brief(&t, &Brief { text: "Done.", change: Some(&json!({ "head": "abc1234" })), to_land: true, ch: &ch, earlier: Some(&[finding]), check: "npm test" });
    measured::sent("watcher", None, "watcher", &watcher_prompt(&[Look { t: &t, role: "worker", lines: "Running the tests\n".into() }], 60_000));
    measured::sent("summarizer", Some(&t), "digest", &sw::digest::prompt::prompt(&sw::digest::source(&t)));

    let (events, _) = journal::read();
    let report = measured::report(&events.iter().collect::<Vec<_>>());
    for (role, cats) in EXPECTED {
        for c in cats {
            let m = report.at("roles").at(role).at("categories").at(c);
            assert!(m.i("bytes") > 0 && m.i("tokens") > 0, "{role}/{c} is not measured: {report}");
        }
    }
    let log = std::fs::read_to_string(journal::dir().join("events.jsonl")).unwrap();
    assert!(!log.contains("Make the thing") && !log.contains("Keep the model") && !log.contains("Step one"), "the journal holds text");
    assert!(events.iter().flat_map(|e| e.arr("parts").to_vec()).all(|p| p.s("hash").len() == 40));
    if let Ok(out) = std::env::var("CONTEXT_BASELINE_OUT") { std::fs::write(out, serde_json::to_string_pretty(&report).unwrap()).unwrap(); }
}
