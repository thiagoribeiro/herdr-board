//! Context checkpoint hints across programs and safe continuity of an autopilot coordinator's own conversation.
use crate::common;
use common::*;
use sw::json::*;
use sw::coordinator::{co::Co, context, state, usage};
use std::path::Path;

fn write(file: &Path, rows: &[Value]) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, rows.iter().map(|r| format!("{r}\n")).collect::<String>()).unwrap();
}
fn wrapped(co: &Co) -> Value {
    let words = context::wrap(co, &json!({ "id": "request", "text": "continue", "context": {} }), None);
    serde_json::from_str(words.split(context::OPEN).nth(1).unwrap().strip_suffix(context::CLOSE).unwrap()).unwrap()
}

#[test]
fn codex_context_is_the_last_request_not_cumulative_tokens_and_follows_compaction() {
    let w = world(); let co = Co::top(&w.socket);
    let file = std::path::PathBuf::from(std::env::var("CODEX_HOME").unwrap()).join("sessions/rollout-root.jsonl");
    let event = |total, last| json!({ "type": "event_msg", "payload": { "type": "token_count", "info": {
        "total_token_usage": { "input_tokens": total, "output_tokens": 10 }, "last_token_usage": { "input_tokens": last } } } });
    let rows = vec![json!({ "type": "turn_context", "payload": { "model": "chosen-model" } }), event(1000000, 180000)];
    write(&file, &rows);
    state::change(&co, |c| { c.put("session", "root"); c.put("run", json!({ "kind": "codex" })); true }).unwrap();
    usage::count(&co);
    assert_eq!(state::get(&co).i("contextTokens"), 180000);
    assert_eq!(state::get(&co).s("observedModel"), "chosen-model");
    assert!(wrapped(&co).b("checkpointSuggested"));
    let mut rows = rows; rows.push(event(1020000, 20000)); write(&file, &rows);
    usage::count(&co);
    assert_eq!(state::get(&co).i("contextTokens"), 20000);
    assert!(!wrapped(&co).b("checkpointSuggested"));
    assert_eq!(usage::count(&co).i("input"), 1020000);
    state::change(&co, |c| { c.put("session", "new-without-a-file"); true }).unwrap();
    assert!(wrapped(&co).at("contextTokens").is_null(), "an older session's context is not the new session's");
    assert!(!wrapped(&co).b("checkpointSuggested"));
}

#[test]
fn pi_context_includes_cached_input_and_retains_its_observed_model() {
    let w = world(); let file = w.base.join("pi.jsonl");
    write(&file, &[json!({ "type": "message", "message": { "role": "assistant", "model": "pi-model", "usage": {
        "input": 10000, "cacheRead": 160000, "cacheWrite": 10000, "output": 400 } } })]);
    let c = sw::agents::read_tokens::pi_tokens(&file, &Value::Null).unwrap();
    assert_eq!((c.i("lastContext"), c.i("n"), c.s("model")), (180000, 180400, "pi-model"));
    assert_eq!(sw::agents::read_tokens::pi_tokens(&file, &c).unwrap(), c);
}

#[test]
fn claude_context_ignores_replayed_old_replies_and_incomplete_usage_parts() {
    let w = world(); let file = w.base.join("claude.jsonl");
    let reply = |id, input, output| json!({ "type": "assistant", "message": { "id": id, "usage": { "input_tokens": input, "output_tokens": output } } });
    write(&file, &[reply("first", 180000, 10), reply("first", 0, 20)]);
    let before = sw::agents::read_tokens::claude_tokens(&file, &Value::Null).unwrap();
    assert_eq!(before.i("lastContext"), 180000);
    write(&file, &[reply("first", 180000, 10), reply("first", 0, 20), reply("latest", 20000, 10), reply("first", 180000, 20), reply("first", 180000, 20)]);
    let after = sw::agents::read_tokens::claude_tokens(&file, &before).unwrap();
    assert_eq!((after.i("lastContext"), after.s("id"), after.at("metrics").i("requests")), (20000, "latest", 2));
}

#[test]
fn coordinator_usage_includes_children_without_mistaking_their_context_for_its_own() {
    let w = world(); let co = Co::top(&w.socket);
    let root = claude_log("root");
    let reply = |id, input| json!({ "type": "assistant", "message": { "id": id, "usage": { "input_tokens": input, "output_tokens": 10 } } });
    write(&root, &[reply("root", 100)]);
    write(&root.with_extension("").join("subagents/agent-child.jsonl"), &[reply("child", 180000)]);
    state::change(&co, |c| { c.put("session", "root"); c.put("run", json!({ "kind": "claude" })); true }).unwrap();
    assert_eq!(usage::count(&co).i("input"), 180100);
    assert_eq!(state::get(&co).at("usageCoverage").i("subagents"), 1);
    assert_eq!(state::get(&co).i("contextTokens"), 100);
    assert!(!wrapped(&co).b("checkpointSuggested"));
    state::change(&co, |c| { c.put("session", "not-saved-yet"); true }).unwrap(); usage::count(&co);
    assert!(state::get(&co).at("usageCoverage").b("partial"));
    assert!(wrapped(&co).at("contextTokens").is_null());
}

#[test]
fn autopilot_can_save_and_checkpoint_only_its_own_conversation_without_widening_permissions() {
    use common::pilot::*;
    let w = pilot_world(); let co = proj(&w);
    w.script(json!({ "coordinator": [{ "status": "working" }, { "status": "working" }] }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none"]); tick(&w);
    in_pane(&w, &pane_of(&co));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    let memory = json!({ "decisions": ["Keep original authorization"], "constraints": [], "questions": ["Keep pending work"] }).to_string();
    assert!(refused(&["coordinator", "memory", &memory]).contains("own conversation"));
    assert!(refused(&["coordinator", "checkpoint", "--machine"]).contains("own conversation"));
    ok(&["coordinator", "memory", &memory, "--project", "proj"]);
    assert!(refused(&["set", "autopilot.approve", "yes"]).contains("cannot change settings"));
    assert!(refused(&["coordinator", "new", "--project", "proj"]).contains("human's"));
    let before = state::get(&co).unwrap();
    state::change(&co, |c| { c.put("contextTokens", 180000); c.put("contextSession", c.t("session")); true }).unwrap();
    ok(&["coordinator", "checkpoint", "--project", "proj"]); drain();
    let after = state::get(&co).unwrap();
    assert_ne!(before.at("session"), after.at("session"));
    for k in ["kind", "model", "effort", "access", "fast"] { assert_eq!(before.at("run").at(k), after.at("run").at(k)); }
    assert_eq!(after.at("memory").at("content").arr("questions"), &[json!("Keep pending work")]);
    assert_eq!(after.arr("checkpoints").len(), 1);
    assert!(after.at("contextTokens").is_null());
    assert!(sw::autopilot::record::is_on(&co));
    assert!(state::get(Co::top(&w.socket)).at("memory").is_null());
    in_pane(&w, "");
}

/// The context block as the coordinator is sent it for `text`, selecting `id`, captured now (as it is at enqueue).
fn asked(co: &Co, id: &str, text: &str) -> (String, Value) {
    block_of(&context::wrap(co, &json!({ "id": "request", "text": text, "said": text, "context": context::capture(co, &json!({ "task": id }), text, &json!({})) }), None))
}
/// The context block inside the words sent, as text and as JSON.
fn block_of(words: &str) -> (String, Value) {
    let block = words.split(context::OPEN).nth(1).unwrap().strip_suffix(context::CLOSE).unwrap().to_string();
    let v = serde_json::from_str(&block).unwrap();
    (block, v)
}
fn mode(m: &str) { sw::store::settings::change::set_value("coordinator.contextMode", &json!(m), &sw::store::settings::lookup::Scope::you()).unwrap(); }

#[test]
fn the_models_projection_is_stable_keeps_what_it_needs_and_leaves_the_snapshot_alone() {
    let w = world(); let co = Co::top(&w.socket);
    let (a, b) = (w.add("Fix the parser"), w.add("Write the docs"));
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    delegate(&a); delegate(&b); settle(&a); settle(&b);
    // `a`: its agent is live and fine, and nothing has moved for a while. `b`: its pane is gone.
    sw::store::tasks::patch(&a, |t| { t.put("review", json!({ "head": "abc", "meets": true, "text": "Looks right.", "findings": [{ "id": "f1", "severity": "low", "subject": "a nit" }] })); }).unwrap();
    sw::store::tasks::patch(&b, |t| { t.put("link", json!({ "pane": "nope" })); t.put("review", json!({ "head": "def", "meets": false, "text": "Needs work." })); }).unwrap();
    sw::clock::advance(46 * 60_000);
    let text = format!("look at {a} and {b}");
    let (legacy, v) = asked(&co, &a, &text);
    assert!(v["tasks"][0].b("ageMs") && v["tasks"][0].b("observedAt") && v.b("capturedAt"), "legacy keeps the snapshot as it is");
    assert!(sw::task_status::snapshot(&task(&a)).b("ageMs"), "the UI's and status --json's snapshot is untouched");
    mode("minimal");
    let (first, v) = asked(&co, &a, &text);
    sw::clock::advance(60 * 60_000);
    let (second, _) = asked(&co, &a, &text);
    assert_eq!(first, second, "no value changes by itself between two messages, a stalled task's 'No change for 46m' included");
    assert!(first.len() < legacy.len());
    for k in ["capturedAt", "contextTokens"] { assert!(v.at(k).is_null(), "{k}"); }
    let (x, y) = (&v["tasks"][0], &v["tasks"][1]);
    assert_eq!((x.s("id"), y.s("id")), (a.as_str(), b.as_str()));
    assert!(x.s("next").starts_with("No change") && !x.s("next").contains(" for "), "{}", x.s("next"));
    for k in ["ageMs", "observedAt", "at", "usage", "since", "for", "seen", "stall"] { assert!(x.at(k).is_null() && y.at(k).is_null(), "{k}"); }
    assert_eq!(v.s("requestId"), "request");
    assert_eq!(v.s("selectedTask"), a);
    assert!(y.at("availability").b("gone"), "an agent that is gone is told, from the live board");
    assert!(x.at("availability").is_null(), "a live agent that is fine is not");
    assert_eq!((x.at("review").s("head"), x.at("review").b("meets"), x.at("review").s("text")), ("abc", true, "Looks right."), "the selected task's review has its text");
    assert!(x.at("review").at("findings").is_null());
    assert_eq!((y.at("review").s("head"), y.at("review").b("meets")), ("def", false));
    assert!(y.at("review").at("text").is_null(), "a task that is not selected has the verdict only");
}

#[test]
fn the_models_memory_and_budget_stay_and_the_task_budget_only_shrinks_the_optional_fields_of_later_tasks() {
    let w = world(); let co = Co::top(&w.socket);
    mode("minimal");
    state::change(&co, |c| { c.put("memory", json!({ "at": 5, "content": { "decisions": ["Keep ñ"], "constraints": [], "questions": [] } })); true }).unwrap();
    let ids: Vec<String> = (0..25).map(|i| w.add(&format!("Task número {i}"))).collect();
    for id in &ids { sw::store::tasks::patch(id, |t| t.put("blocked", "é".repeat(900))).unwrap(); }
    let (block, v) = asked(&co, &ids[0], &ids.join(" "));
    assert_eq!(v["memory"], json!({ "decisions": ["Keep ñ"], "constraints": [], "questions": [] }));
    let tasks = v["tasks"].as_array().unwrap();
    assert_eq!(tasks.iter().map(|t| t.s("id")).collect::<Vec<_>>(), ids.iter().map(String::as_str).collect::<Vec<_>>(), "none is dropped, the selected first");
    let whole = tasks.iter().filter(|t| t.b("blocked")).count();
    assert!((1..25).contains(&whole), "some stay whole, the later ones shrink: {whole}");
    assert!(tasks[0].b("blocked") && !tasks[24].b("blocked"));
    assert!(tasks.iter().all(|t| ["id", "title", "stage", "state", "owner"].iter().all(|k| t.b(k))), "the identity is never cut");
    assert!(tasks[0].s("blocked").ends_with('é') && block.len() < 40000);
    // The selected task is whole wherever it stands, even after others that used up the budget: a request whose
    // captured tasks came with the selected one last.
    let last = ids.last().unwrap();
    let stubs: Vec<Value> = ids.iter().map(|i| json!({ "id": i })).collect();
    let words = context::wrap(&co, &json!({ "id": "r", "text": "x", "context": { "selectedTask": last, "tasks": stubs } }), None);
    let (_, v) = block_of(&words);
    let tasks = v["tasks"].as_array().unwrap();
    assert!(tasks[24].b("blocked") && tasks[24].s("id") == last.as_str(), "the selected task, last of 25, is not shrunk");
    assert!(!tasks[23].b("blocked"), "the ones before it are, once the budget is spent");
}

#[test]
fn a_task_gone_by_the_time_it_is_sent_is_marked_and_the_others_keep_what_they_have() {
    let w = world(); let co = Co::top(&w.socket);
    let (a, b) = (w.add("Keep me"), w.add("Remove me"));
    mode("minimal");
    let ctx = context::capture(&co, &json!({ "task": a }), &format!("{a} {b}"), &json!({}));
    sw::store::tasks::remove(&b);
    let (_, v) = block_of(&context::wrap(&co, &json!({ "id": "r", "text": "x", "context": ctx }), None));
    let (x, y) = (&v["tasks"][0], &v["tasks"][1]);
    assert!(x.s("title") == "Keep me" && x.b("stage") && x.at("missing").is_null(), "{x}");
    assert_eq!((y.s("id"), y.b("missing")), (b.as_str(), true));
}
