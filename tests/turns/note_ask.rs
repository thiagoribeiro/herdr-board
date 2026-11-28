//! A turn that ends with no closing note: the board asks the agent once, by itself, to close with one (no Coordinator is
//! woken, the tasks waiting for it do not fail); only a second stop without a note waits for you, and a turn you typed in
//! its terminal is never asked (docs/how-work-gets-done.md).
use crate::common;
use common::*;
use serde_json::json;
use sw::herdr::Herdr;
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
fn a_task_waiting_after_one_asked_for_its_note_does_not_fail_and_no_coordinator_is_woken() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [quiet(), { "status": "working" }] }));
    let a = w.add("Asked");
    let flags = sw::cli::flags::parse(&["add", "Waits", "--repo", &w.root_str(), "--after", &a].map(String::from));
    let b = sw::cli::tasks::command("add", &flags).map_err(|e| e.msg).unwrap().0.t("id");
    delegate(&a);
    delegate(&b);
    let t = settle(&a);
    assert_eq!(t.s("stage"), "working", "the ask is out and the agent is on it");
    assert_eq!(sw::after::stand_of(&a), sw::after::Stand::Open);
    assert_eq!((row(&a).s("state"), task(&b).s("stage")), ("working", "after"));
    let says = sw::shown::row_says::sentence(&sw::shown::states::as_row(&row(&b))).text();
    assert!(!says.contains("failed"), "{says}");
    // nothing a coordinator on autopilot would look after
    assert_eq!(sw::autopilot::care::need_of(&t, false), None);
}

#[test]
fn a_turn_you_typed_in_its_terminal_that_ends_without_a_note_is_held_with_nothing_typed_into_your_session() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [quiet(), quiet()] }));
    let id = w.add("Typed by you");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "nosummary");
    let pane = task(&id).at("link").t("pane");
    w.script(json!({ "worker": [quiet()] }));
    Herdr::new(Some(w.socket.clone())).agent_prompt(&pane, "one more thing").unwrap();
    on_pane(&w, &pane);
    assert_eq!(settle(&id).s("stage"), "nosummary");
    let p = prompts(&w, &pane);
    assert_eq!((p.len(), p.last().map(String::as_str)), (3, Some("one more thing")), "{p:?}");
}

#[test]
fn a_hooked_agent_is_asked_for_its_final_message_and_never_for_a_file() {
    let words = sw::finish::ask_note::words(false);
    assert!(words.contains("final message") && !words.contains("closing-note.md"), "{words}");
    assert!(!words.contains(&sw::store::files::data_dir().display().to_string()), "{words}");
    assert!(!sw::finish::ask_note::words(true).contains("final message"));
}
