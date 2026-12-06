//! The adaptive checkpoint (`coordinator.checkpoint`): the board starts the Coordinator's fresh conversation between
//! two turns once its measured context passes a share of the budget, and only with memory saved after the last request.
use crate::common;
use common::*;
use sw::coordinator::{checkpoint, co::Co, context, requests, state};
use sw::json::*;

fn drain() { flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); }
/// A coordinator that has answered once, whose conversation has measured `tokens` of context and whose memory is saved
/// after that (`fresh_memory`) or before the last request. A request is then queued.
fn setup(settings: Value, tokens: i64, fresh_memory: bool) -> (World, Co) {
    let mut s = json!({ "coordinator.agent": "claude", "review.when": "never" });
    for (k, v) in settings.as_object().unwrap() { s[k] = v.clone(); }
    let w = world_with(Opts { repo: true, settings: s, ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HERDR_COOKER_COORDINATOR_DIR", &home) };
    let co = Co::top(&w.socket);
    requests::send(&w.root, "first", false, "", &w.socket).unwrap(); drain();
    let session = state::get(&co).unwrap().t("session");
    let log = claude_log(&session);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, format!("{}\n", json!({ "type": "assistant", "message": { "id": "r1", "usage": { "input_tokens": tokens, "output_tokens": 10 } } }))).unwrap();
    let saved = json!({ "decisions": ["Keep the choice"], "constraints": [], "questions": [] });
    context::remember(&co, &saved).unwrap();
    if !fresh_memory { state::change(&co, |c| { c.obj_mut("memory").put("at", 0); true }).unwrap(); }
    requests::send(&w.root, "second", false, "", &w.socket).unwrap(); drain();
    (w, co)
}
fn adaptive(mode: &str) -> Value { json!({ "coordinator.checkpoint": mode, "coordinator.contextBudget": "100k" }) }

#[test]
fn over_its_share_with_memory_saved_the_board_starts_the_fresh_conversation_and_the_request_goes_there() {
    let (_w, co) = setup(adaptive("adaptive"), 90000, true);
    let after = state::get(&co).unwrap();
    assert_eq!(after.arr("checkpoints").len(), 1);
    assert_eq!((after.at("checkpoints")[0].s("by"), after.at("checkpoints")[0].i("tokens")), ("adaptive", 90000));
    assert_eq!(after.at("memory").at("content").arr("decisions"), &[json!("Keep the choice")]);
    assert_ne!(after.at("checkpoints")[0].s("session"), after.s("session"));
    assert!(after.arr("queue").is_empty());
    assert_eq!(after.s("last"), "second");
}

#[test]
fn nothing_is_started_when_manual_under_the_share_without_fresh_memory_or_with_no_budget() {
    for (settings, tokens, fresh) in [(adaptive("manual"), 150000, true), (adaptive("adaptive"), 70000, true), (adaptive("adaptive"), 90000, false),
        (json!({ "coordinator.checkpoint": "adaptive", "coordinator.contextBudget": "none" }), 150000, true)] {
        let (_w, co) = setup(settings.clone(), tokens, fresh);
        let after = state::get(&co).unwrap();
        assert!(after.arr("checkpoints").is_empty(), "{settings} {tokens} {fresh}");
        assert_eq!(after.s("last"), "second");
    }
}

#[test]
fn the_hint_comes_at_the_share_when_adaptive_and_at_the_budget_when_manual() {
    for (mode, at_85k) in [("adaptive", true), ("manual", false)] {
        let (_w, co) = setup(adaptive(mode), 10, false);
        state::change(&co, |c| { c.put("contextTokens", 85000); c.put("contextSession", c.t("session")); true }).unwrap();
        assert_eq!(checkpoint::over(&co, &state::get(&co).unwrap()), at_85k, "{mode}");
    }
}

#[test]
fn the_rules_name_the_checkpoint_the_coordinator_runs_only_when_manual() {
    for (mode, runs) in [("manual", true), ("adaptive", false)] {
        let w = world_with(Opts { repo: true, settings: json!({ "coordinator.checkpoint": mode }), ..Default::default() });
        let rules = sw::coordinator::rules::rules_of(&Co::top(&w.socket), "board");
        assert_eq!(rules.contains("then run board coordinator checkpoint"), runs, "{mode}");
        assert!(rules.contains("When checkpointSuggested is true"), "{mode}");
    }
}
