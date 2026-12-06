//! The Coordinator's context by revision (`coordinator.contextMode` delta): a full block first, then only what changed
//! since the cursor, the cursor moving only when the delivery is confirmed, and a full block again when it is lost.
use crate::common;
use common::*;
use sw::coordinator::{co::Co, context, state};
use sw::json::*;

fn mode(m: &str) { sw::store::settings::change::set_value("coordinator.contextMode", &json!(m), &sw::store::settings::lookup::Scope::you()).unwrap(); }
/// A coordinator in conversation `session`, in delta mode, its memory saved.
fn setup(w: &World) -> Co {
    let co = Co::top(&w.socket);
    mode("delta");
    state::change(&co, |c| { c.put("session", "s1"); c.put("memory", json!({ "at": 5, "content": { "decisions": ["Keep it"], "constraints": [], "questions": [] } })); true }).unwrap();
    co
}
/// The block sent for request `id`, about `tasks` (the first selected), as text and as JSON.
fn block(co: &Co, id: &str, tasks: &[&str]) -> (String, Value) {
    let stubs: Vec<Value> = tasks.iter().map(|t| json!({ "id": t })).collect();
    let words = context::wrap(co, &json!({ "id": id, "text": "x", "context": { "selectedTask": tasks[0], "tasks": stubs } }), None);
    let text = words.split(context::OPEN).nth(1).unwrap().strip_suffix(context::CLOSE).unwrap().to_string();
    let v = serde_json::from_str(&text).unwrap();
    (text, v)
}
/// A block handed over and confirmed.
fn sent(co: &Co, id: &str, tasks: &[&str]) -> (String, Value) { let b = block(co, id, tasks); context::delivered(co, id); b }
fn ids(v: &Value) -> Vec<&str> { v.arr("tasks").iter().map(|t| t.s("id")).collect() }

#[test]
fn a_full_block_goes_first_then_only_what_changed_and_what_was_cleared() {
    let w = world(); let co = setup(&w);
    let (a, b) = (w.add("Fix the parser"), w.add("Write the docs"));
    let (first_text, first) = sent(&co, "r1", &[&a, &b]);
    assert!(first.b("full") && first.at("since").is_null() && first.s("revision").len() == 12);
    assert_eq!(ids(&first), [a.as_str(), b.as_str()]);
    assert!(first.b("memory") && first.at("revs").b("memory") && first.at("revs").b(&a) && first.at("revs").b(&b));
    // Nothing changed: the revisions alone, and the same revision.
    let (text, same) = sent(&co, "r2", &[&a, &b]);
    assert!(same.at("full").is_null() && same.at("tasks").is_null() && same.at("memory").is_null());
    assert_eq!((same.s("since"), same.s("revision")), (first.s("revision"), first.s("revision")));
    assert_eq!(same.at("revs"), first.at("revs"));
    assert_eq!((same.s("requestId"), same.s("selectedTask")), ("r2", a.as_str()));
    assert!(same.b("resync") && text.len() * 2 < first_text.len(), "{} of {}", text.len(), first_text.len());
    // One task changed: its whole projection, no other.
    sw::store::tasks::patch(&b, |t| t.put("blocked", "Waiting for the key")).unwrap();
    let (_, changed) = sent(&co, "r3", &[&a, &b]);
    assert_eq!(ids(&changed), [b.as_str()]);
    assert_eq!(changed["tasks"][0].s("blocked"), "Waiting for the key");
    assert_ne!(changed.s("revision"), first.s("revision"));
    assert_eq!(changed.s("since"), first.s("revision"));
    assert_ne!(changed.at("revs").at(&b), first.at("revs").at(&b));
    // A field cleared is a task sent whole without it; a memory cleared is named.
    sw::store::tasks::patch(&b, |t| { t.remove("blocked"); }).unwrap();
    state::change(&co, |c| { c.remove("memory"); true }).unwrap();
    let (_, cleared) = sent(&co, "r4", &[&a, &b]);
    assert_eq!(ids(&cleared), [b.as_str()]);
    assert!(cleared["tasks"][0].at("blocked").is_null());
    assert_eq!(cleared.at("cleared"), &json!(["memory"]));
    assert!(cleared.at("revs").at("memory").is_null());
    assert!(sent(&co, "r5", &[&a, &b]).1.at("cleared").is_null(), "said once");
}

#[test]
fn the_cursor_moves_only_when_the_delivery_is_confirmed() {
    let w = world(); let co = setup(&w);
    let a = w.add("Fix the parser");
    let (one, _) = block(&co, "r1", &[&a]);
    assert_eq!(block(&co, "r1", &[&a]).0, one, "a retry gets the same block");
    context::delivered(&co, "another");
    assert_eq!(block(&co, "r1", &[&a]).0, one, "another request's confirmation moves nothing");
    context::delivered(&co, "r1");
    let (_, next) = block(&co, "r2", &[&a]);
    assert!(next.at("full").is_null() && next.at("tasks").is_null());
    // r2 was lost between sending and confirming: r3 is still a delta of r1's.
    let (_, again) = block(&co, "r3", &[&a]);
    assert_eq!(again.s("since"), next.s("since"));
}

#[test]
fn a_full_block_goes_again_for_another_conversation_a_resync_a_shrunk_context_and_after_many_deltas() {
    let w = world(); let co = setup(&w);
    let a = w.add("Fix the parser");
    let full = |co: &Co, id: &str| sent(co, id, &[&a]).1.b("full");
    assert!(full(&co, "r1") && !full(&co, "r2"));
    state::change(&co, |c| { c.put("session", "s2"); true }).unwrap();
    assert!(full(&co, "r3"), "another conversation: a checkpoint, a new one, a fallback");
    assert!(!full(&co, "r4"));
    sw::coordinator::context::resync(&co).unwrap();
    assert!(full(&co, "r5"), "the coordinator asked");
    assert!(!full(&co, "r6"));
    // Its observed context: a fall of more than a third since the cursor moved is a compaction.
    let tokens = |n: i64| state::change(&co, |c| { c.put("contextSession", "s2"); c.put("contextTokens", n); true }).unwrap();
    tokens(90_000);
    assert!(!full(&co, "r7"), "it grew: the cursor now remembers 90k");
    tokens(70_000);
    assert!(!full(&co, "r8"), "a smaller fall is no compaction");
    tokens(40_000);
    assert!(full(&co, "r9"));
    // The safety net: a full block after 25 deltas in a row.
    for i in 0..25 { assert!(!full(&co, &format!("d{i}")), "delta {i}"); }
    assert!(full(&co, "after"), "the 26th is full");
    assert!(!full(&co, "then"));
}

#[test]
fn the_other_modes_keep_no_cursor_and_capture_only_what_the_models_view_needs() {
    let w = world(); let co = Co::top(&w.socket);
    let a = w.add("Fix the parser");
    state::change(&co, |c| { c.put("session", "s1"); true }).unwrap();
    let ctx = |co: &Co| context::capture(co, &json!({ "task": a }), "x", &json!({}));
    assert!(ctx(&co)["tasks"][0]["ageMs"].is_number(), "legacy captures the snapshot");
    mode("minimal");
    assert_eq!(ctx(&co)["tasks"][0], json!({ "id": a }), "minimal captures the id: the view is made once, when it is sent");
    let (_, v) = block(&co, "r1", &[&a]);
    context::delivered(&co, "r1");
    assert!(v.at("revision").is_null() && v.arr("tasks")[0].b("title"));
    let c = state::get(&co).unwrap();
    assert!(c.at("ctxNext").is_null() && c.at("ctxCursor").is_null());
}

#[test]
fn the_rules_explain_the_delta_block_only_in_that_mode_and_resync_names_its_own_coordinator() {
    let w = world(); let co = Co::top(&w.socket);
    let rules = |co: &Co| sw::coordinator::rules::rules_of(co, "/bin/board");
    mode("minimal");
    assert!(!rules(&co).contains("resync"));
    mode("delta");
    assert!(rules(&co).contains("`revs`") && rules(&co).contains("board coordinator resync:"), "the top-level one needs no flag");
    let project = Co::project(&w.socket, "proj");
    assert!(rules(&project).contains("board coordinator resync --project proj:"));
    state::change(&project, |c| { c.put("session", "s1"); true }).unwrap();
    let a = w.add("Fix the parser");
    assert_eq!(block(&project, "r1", &[&a]).1.at("resync"), &json!(null), "a full block has no hint");
    context::delivered(&project, "r1");
    assert_eq!(block(&project, "r2", &[&a]).1.s("resync"), "coordinator resync --project proj");
}
