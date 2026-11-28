//! A turn that ends with no closing note: the board asks the agent once, by itself, to close with one (no Coordinator is
//! woken, the tasks waiting for it do not fail); only a second stop without a note waits for you (docs/closing-notes.md).
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

fn quiet() -> serde_json::Value { json!({ "note": null, "screen": "I stopped here\n> " }) }
fn pane_prompts(w: &World, id: &str) -> Vec<String> { prompts(w, &task(id).at("link").t("pane")) }

#[test]
fn an_agent_that_stops_without_a_note_is_asked_once_and_its_note_then_finishes_the_task() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "x.txt": "x\n" }, "commit": "x", "note": null, "screen": "I stopped here\n> " }, { "note": "Done." }] }));
    let id = w.add("No note at first");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("summary")), ("approval", "Done."));
    let p = pane_prompts(&w, &id);
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(p[1].contains("ended without a closing summary") && p[1].contains("run the tests"), "{}", p[1]);
    // a kind with no hook is told the file, once, by the rules every prompt carries
    assert_eq!(p[1].matches("closing-note.md").count(), 1, "{}", p[1]);
}

#[test]
fn an_agent_that_stops_again_without_a_note_waits_for_you_with_a_clear_message() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [quiet(), quiet(), quiet()] }));
    let id = w.add("Never a note");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("msg")), ("nosummary", sw::finish::ask_note::AGAIN));
    assert_eq!(pane_prompts(&w, &id).len(), 2, "asked once, never a third time");
    assert_eq!(row(&id).s("state"), "error");
}

#[test]
fn a_task_waiting_for_one_asked_for_its_note_does_not_fail() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [quiet(), { "status": "working" }] }));
    let a = w.add("Asked");
    delegate(&a);
    let t = settle(&a);
    assert_eq!(t.s("stage"), "working", "the ask is out and the agent is on it");
    assert_eq!(sw::after::stand_of(&a), sw::after::Stand::Open);
    assert_eq!(row(&a).s("state"), "working");
}

#[test]
fn a_hooked_agent_is_asked_for_its_final_message_and_never_for_a_file() {
    let words = sw::finish::ask_note::words(false);
    assert!(words.contains("final message") && !words.contains("closing-note.md"), "{words}");
    assert!(!words.contains(&sw::store::files::data_dir().display().to_string()), "{words}");
    assert!(!sw::finish::ask_note::words(true).contains("final message"));
}
