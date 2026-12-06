//! `worker.handoff compact` (docs/coordinator-economy.md#handoff): the planner's structured handoff checked and handed to
//! the builder, the reviewer's requirements, a restart's brief with everything people said (each once, up to a cap), and
//! what a task waited for under one budget. With `full` (the default) every text is as it was.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;
use sw::plan as P;
use sw::store::said_by::note_person;
use sw::store::settings::{change::set_value, lookup::Scope};
use sw::store::tasks::patch;

const HANDOFF: &str = r#"{"requirements":[{"id":"R1","text":"The parser keeps   comments.","accept":"a test with a comment"},{"id":"R2","text":"No new crate."}],"decisions":[{"text":"Parse in one pass","why":"it is faster"}],"rejected":[{"what":"A regex","why":"nesting"}],"refs":[{"path":"src/parse.rs","symbol":"parse"}],"open":["Which edition?"]}"#;
fn compact() { set_value("worker.handoff", &json!("compact"), &Scope::you()).unwrap(); }
/// A file's time, set (never waited for): `secs` after an hour ago.
fn touch(path: &std::path::Path, secs: u64) {
    let at = std::time::SystemTime::now() - std::time::Duration::from_secs(3600) + std::time::Duration::from_secs(secs);
    std::fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
}
/// A task with an approved plan, and `handoff` saved after it (none: no file).
fn planned(w: &World, handoff: Option<&str>) -> String {
    let id = w.add("Build the thing");
    patch(&id, |t| t.put("plan", json!({ "approvedAt": 1 }))).unwrap();
    P::write_plan(&task(&id), "Step one. Step two.").unwrap();
    touch(&P::plan_file(&task(&id)), 0);
    if let Some(h) = handoff { let f = P::plan_folder(&task(&id)).join("handoff.json"); std::fs::write(&f, h).unwrap(); touch(&f, 10); }
    id
}

#[test]
fn a_valid_handoff_is_handed_with_its_requirements_as_written_and_the_default_is_unchanged() {
    let w = world();
    let id = planned(&w, Some(HANDOFF));
    let plain = P::handed(&task(&id));
    assert!(!plain.contains("R1") && plain.contains("plan.md"));
    compact();
    let t = task(&id);
    let words = P::handed(&t);
    assert!(words.starts_with(&plain), "{words}");
    for part in ["- R1: The parser keeps   comments. (accepted when: a test with a comment)", "- R2: No new crate.", "- Parse in one pass — it is faster", "- A regex — nesting", "- src/parse.rs — parse", "- Which edition?"] { assert!(words.contains(part), "{part} in {words}"); }
    // The planner asked for it, and a planner's rule says so only in this mode.
    assert!(P::planner_rule(&t).contains("handoff.json"));
    set_value("worker.handoff", &json!("full"), &Scope::you()).unwrap();
    assert!(!P::planner_rule(&task(&id)).contains("handoff.json") && P::handed(&task(&id)) == plain);
}

#[test]
fn a_handoff_that_is_missing_invalid_too_long_or_older_than_the_plan_is_none_and_the_original_way_holds() {
    let w = world();
    compact();
    let plain = |id: &str| { set_value("worker.handoff", &json!("full"), &Scope::you()).unwrap(); let s = P::handed(&task(id)); compact(); s };
    let (big, fits) = (format!(r#"{{"requirements":[{{"id":"R1","text":"{}"}}]}}"#, "x".repeat(16001)), format!(r#"{{"requirements":[{{"id":"R1","text":"{}"}}]}}"#, "x".repeat(15000)));
    assert!(P::handoff::read(&task(&planned(&w, Some(&fits)))).is_some(), "under the cap it is valid");
    for bad in [None, Some("not json"), Some(r#"{"requirements":[]}"#), Some(r#"{"requirements":[{"id":"R1"}]}"#), Some(r#"{"decisions":[]}"#), Some(big.as_str())] {
        let id = planned(&w, bad);
        assert!(P::handoff::read(&task(&id)).is_none(), "{:?}", bad.map(|b| b.len()));
        assert_eq!(P::handed(&task(&id)), plain(&id));
    }
    // A plan written again after its handoff: the handoff is of the old plan.
    let id = planned(&w, Some(HANDOFF));
    assert!(P::handoff::read(&task(&id)).is_some());
    P::write_plan(&task(&id), "A new plan.").unwrap();
    touch(&P::plan_file(&task(&id)), 20);
    assert!(P::handoff::read(&task(&id)).is_none());
}

#[test]
fn the_reviewer_gets_the_requirements_and_not_the_builders_own_account_when_there_is_a_diff() {
    use sw::finish::review_brief::{review_brief, Brief};
    let w = world();
    let id = planned(&w, Some(HANDOFF));
    let brief = |to_land: bool| { let t = task(&id); let ch = sw::store::settings::lookup::work(Some(&t)); review_brief(&t, &Brief { text: "I did it all, trust me.", change: Some(&json!({ "head": "abc1234", "range": "a..b" })), to_land, ch: &ch, earlier: None, check: "npm test" }) };
    let (plain_land, plain_no) = (brief(true), brief(false));
    assert!(!plain_land.contains("R1") && plain_land.contains("trust me"));
    compact();
    let (land, no) = (brief(true), brief(false));
    assert!(land.contains("- R1: The parser keeps   comments.") && land.contains("- R2: No new crate."), "{land}");
    assert!(!land.contains("trust me") && land.contains("git diff"), "the claim is no evidence where there is a diff");
    assert!(no.contains("trust me") && no.contains("R2"), "without a diff it is all there is to go on");
    assert!(plain_no.contains("trust me"));
}

#[test]
fn a_restarts_brief_keeps_every_decision_each_once_up_to_a_cap_and_says_how_many_are_left_out() {
    let w = world();
    let id = w.add("Long job");
    for i in 0..10 { note_person(&id, "you", &format!("Rule {i}: do it this way.")); }
    note_person(&id, "you", "Use   tabs");   // said, replaced, said again: the last stands where it was said
    note_person(&id, "you", "Use spaces");
    note_person(&id, "you", "Use tabs");
    patch(&id, |t| t.put("steps", json!([{ "at": 1, "msg": "Tests pass" }, { "at": 2, "msg": "Docs" }, { "at": 3, "msg": "Tests  pass" }]))).unwrap();
    let plain = sw::delegate::brief::brief(&task(&id), "");
    assert!(!plain.contains("Rule 0") && plain.contains("Use spaces") && plain.contains("Tests  pass") && plain.contains("Tests pass"));
    compact();
    let all = sw::delegate::brief::brief(&task(&id), "");
    for i in 0..10 { assert!(all.contains(&format!("Rule {i}:")), "Rule {i}"); }
    assert_eq!(all.matches("Use").count(), 2, "{all}");
    assert!(all.find("Use spaces") < all.find("Use tabs") && !all.contains("Use   tabs"), "{all}");
    assert_eq!(all.matches("Tests").count(), 1, "steps once: {all}");
    assert!(!all.contains("left out"));
    // Only what is not the same, exactly: a likeness is not a repeat.
    note_person(&id, "you", "Use tab");
    assert_eq!(sw::delegate::brief::brief(&task(&id), "").matches("Use").count(), 3);
    // A long task: the newest stay whole up to the cap, and the rest is counted.
    for i in 0..10 { note_person(&id, "you", &format!("Long {i} {}", "x".repeat(1000))); }
    let capped = sw::delegate::brief::brief(&task(&id), "");
    assert!(capped.contains("Long 9 ") && capped.contains("Long 5 ") && !capped.contains("Long 4 "), "{}", capped.len());
    let left: usize = capped.split("- (").nth(1).and_then(|s| s.split(' ').next()).and_then(|n| n.parse().ok()).expect("a count");
    assert!(capped.contains(&format!("({left} earlier ones left out: board details {id}")) && left == 18, "13 said before and 10 long ones, 5 of them fit: {left}");
}

#[test]
fn what_a_task_waited_for_shares_one_budget_and_its_findings_are_never_cut() {
    let w = world();
    let deps: Vec<String> = (0..4).map(|i| { let id = w.add(&format!("Dep {i}")); patch(&id, |t| { t.put("said", format!("{}{}", "n".repeat(5000), i)); t.put("review", json!({ "text": "f".repeat(6000), "problems": [] })); }).unwrap(); id }).collect();
    let after = |id: &str| { patch(id, |t| t.put("after", json!(deps))).unwrap(); let mut t = task(id); sw::after::handed::hand_over(&mut t, false); t };
    let one = w.add("Waits");
    let plain = after(&one);
    for d in plain.arr("afterDone") { assert!(d.s("note").chars().count() < 4100 && d.s("review").contains("Cut here"), "full: 4000 each, findings cut too"); }
    compact();
    let two = w.add("Waits too");
    let t = after(&two);
    let notes: usize = t.arr("afterDone").iter().map(|d| d.s("note").chars().filter(|c| *c == 'n').count()).sum();
    assert!(notes <= 12000 && notes >= 4 * 1000, "{notes}");
    for d in t.arr("afterDone") { assert_eq!(d.s("review").chars().filter(|c| *c == 'f').count(), 6000, "an open finding is whole"); }
    // One alone keeps the same 4000 as before.
    let three = w.add("Waits for one");
    patch(&three, |t| t.put("after", json!([deps[0]]))).unwrap();
    let mut t = task(&three); sw::after::handed::hand_over(&mut t, false);
    assert!(t.arr("afterDone")[0].s("note").chars().filter(|c| *c == 'n').count() == 4000);
}
