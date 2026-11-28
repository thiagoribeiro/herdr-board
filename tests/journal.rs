//! The local journal and `herdr-board metrics`: lines written by several writers at once stay whole, a half-written
//! line spoils nothing, a counter read twice is counted once, the report splits working from waiting for you, what is
//! not known is not zero, and the journal can be turned off and deleted.
use crate::common;
use common::*;
use serde_json::json;
use sw::clock;
use sw::journal::{self, metrics};
use sw::json::*;
use sw::store::tasks::patch;

fn spent(id: &str, n: f64) { patch(id, |t| { t.put("spent", json!({ "byRole": { "worker": { "input": n, "output": n, "requests": 1 } } })); }).unwrap(); }
fn kinds(id: &str) -> Vec<String> { journal::read().0.iter().filter(|e| e.s("taskId") == id).map(|e| e.t("eventType")).collect() }

#[test]
fn concurrent_writers_leave_whole_lines() {
    let _w = world();
    let hs: Vec<_> = (0..8).map(|i| std::thread::spawn(move || { for n in 0..50 { journal::write(&[journal::event("test.line", None, json!({ "w": i, "n": n }))]); } })).collect();
    for h in hs { h.join().unwrap(); }
    let (events, bad) = journal::read();
    assert_eq!((events.iter().filter(|e| e.s("eventType") == "test.line").count(), bad), (400, 0));
}

#[test]
fn a_half_written_line_is_skipped_and_spoils_no_other() {
    let _w = world();
    journal::write(&[journal::event("test.a", None, json!({}))]);
    { use std::io::Write; std::fs::OpenOptions::new().append(true).open(journal::dir().join("events.jsonl")).unwrap().write_all(br#"{"schemaVersion":1,"eventId":"x","ev"#).unwrap(); }
    journal::write(&[journal::event("test.b", None, json!({}))]);
    let (events, bad) = journal::read();
    assert_eq!((events.iter().map(|e| e.t("eventType")).collect::<Vec<_>>(), bad), (vec!["test.a".to_string(), "test.b".into()], 1));
}

#[test]
fn a_counter_read_twice_counts_once_and_unknown_is_not_zero() {
    let w = world();
    let (a, b) = (w.add("One"), w.add("Two"));
    spent(&a, 10.0);
    patch(&a, |t| t.put("msg", "again")).unwrap(); // the same counter, written again
    spent(&a, 15.0);
    let r = metrics::report(0, "", "");
    let row = |id: &str| r.arr("tasks").iter().find(|t| t.s("id") == id).cloned().unwrap();
    assert_eq!((row(&a).at("tokens").f("input"), row(&a).at("tokens").f("output"), row(&a).at("tokens").f("requests")), (15.0, 15.0, 1.0));
    assert!(row(&b).at("tokens").is_null(), "no usage event: unknown, not 0");
    assert_eq!(r.at("roles").at("worker").f("total"), 30.0);
    assert!(r.at("roles").at("watcher").is_null(), "no call, no row");
    assert_eq!(r.i("tasksWithTokens"), 1);
}

/// One assistant reply of `tokens` tokens, appended to a Claude conversation.
fn reply(file: &std::path::Path, n: i64, tokens: i64) {
    use std::io::Write;
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let line = json!({ "type": "assistant", "uuid": format!("a{n}"), "message": { "id": format!("msg_{n}"), "role": "assistant", "usage": { "input_tokens": tokens, "output_tokens": 0 }, "content": [] } });
    std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap().write_all(format!("{line}\n").as_bytes()).unwrap();
}

#[test]
fn a_conversations_tokens_stay_its_roles_whoever_asks_for_the_count() {
    let w = world();
    let id = w.add("One");
    let file = std::path::PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects").join("x").join("rev-1.jsonl");
    patch(&id, |t| { t.put("reviewSession", "rev-1"); t.obj_mut("link").put("reviewer", json!({ "kind": "claude" })); }).unwrap();
    reply(&file, 1, 300_000);
    sw::limits::spent::count(&id, "reviewer", 2000).unwrap();
    reply(&file, 2, 500_000); // the reviewer's file grows, and the worker's role asks for the count
    patch(&id, |t| { t.put("reviewSession", serde_json::Value::Null); t.obj_mut("link").put("reviewer", serde_json::Value::Null); }).unwrap();
    sw::limits::spent::count(&id, "agent", 2000).unwrap();
    let roles = metrics::report(0, "", &id);
    let by = roles.at("roles");
    assert_eq!((by.at("reviewer").f("total"), by.at("worker").is_null()), (800_000.0, true), "{by}");
}

#[test]
fn the_report_counts_watcher_calls_without_inventing_tokens_and_takes_a_repo_by_its_key() {
    let w = world();
    let id = w.add("One");
    journal::write(&[journal::event("watcher.called", None, json!({ "role": "watcher" })), journal::event("usage.observed", None, json!({ "role": "coordinator", "repo": "other", "usage": { "input": 5 } }))]);
    let r = metrics::report(0, "", "");
    assert_eq!((r.at("roles").at("watcher").i("calls"), r.at("roles").at("watcher").at("total").is_null()), (1, true));
    let repo = task(&id).t("repo");
    let key = sw::store::keys::repo_keys().get(&repo).cloned().unwrap_or_default();
    let said = |flag: &str| metrics::command("", flag, "", false).unwrap().0.i("events");
    assert!(!key.is_empty() && said(&key) == said(&repo) && said(&repo) > 0, "{key}");
}

#[test]
fn lead_time_is_split_into_working_and_waiting_for_the_human() {
    clock::set(Some(1_000_000));
    let w = world();
    let id = w.add("One");
    clock::set(Some(journal::read().0.iter().find(|e| e.s("taskId") == id).unwrap().i("occurredAt"))); // adding may move the clock
    for (after, stage) in [(1000, "working"), (60_000, "approval"), (120_000, "merging"), (10_000, "done")] {
        clock::advance(after);
        patch(&id, |t| { t.put("stage", stage); if stage == "done" { t.put("mergedAt", clock::now()); } }).unwrap();
    }
    assert_eq!(kinds(&id), ["task.created", "task.state_changed", "task.delegated", "agent.started", "task.state_changed", "agent.turn_ended", "task.state_changed", "task.state_changed", "task.merged"]);
    let r = metrics::report(0, "", &id);
    let t = &r.arr("tasks")[0];
    assert_eq!((t.i("leadMs"), t.i("workingMs"), t.i("waitingForHumanMs"), t.i("queuedMs")), (191_000, 70_000, 120_000, 1000));
    assert!(metrics::say(&r).contains("3m11s"));
    // a task not merged has no lead time: unknown
    let other = w.add("Two");
    assert!(metrics::report(0, "", &other).arr("tasks")[0].at("leadMs").is_null());
    clock::set(None);
}

#[test]
fn it_can_be_turned_off_and_deleted() {
    let w = world();
    let you = sw::store::settings::lookup::Scope::you();
    sw::store::settings::change::set_value("board.journal", &json!(false), &you).unwrap();
    let _ = w.add("Off");
    assert_eq!(journal::read().0.len(), 0);
    sw::store::settings::change::set_value("board.journal", &json!(true), &you).unwrap();
    let _ = w.add("On");
    assert!(!journal::read().0.is_empty());
    assert_eq!(metrics::command("", "", "", true).unwrap().1, "The journal is deleted.");
    assert_eq!(journal::read().0.len(), 0);
}
