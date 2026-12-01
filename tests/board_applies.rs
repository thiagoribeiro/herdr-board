//! One decision for whether a key does something now (update/applies.rs), seen from outside: in each state below,
//! picking a line of the ? menu does exactly what pressing its key does (the same jobs, message and question); a key
//! with no line that shares the text box's chords gives way to the text box; and the web board's More list is the
//! terminal's menu, less what the page shows another way.
use crate::common;
use common::board::{open, web, Board};
use common::*;
use serde_json::json;
use sw::board::keys::{chord, entry, Press, K};
use sw::board::state::Held;
use sw::board::update::{menu::items, update, Effect, Event};
use sw::json::*;

fn put(id: &str, v: serde_json::Value) { sw::store::tasks::update(id, |t| { for (k, x) in v.as_object().unwrap() { t.put(k, x.clone()); } Ok(sw::store::tasks::Change::Write) }).unwrap(); }
/// Keys pressed on the board alone: what they ask for is not run, so nothing on disk changes.
fn keys(b: &mut Board, ks: &[Press]) -> Vec<Effect> { ks.iter().flat_map(|p| update(&mut b.s, Event::Key(p.clone()))).collect() }
fn ch(c: &str) -> Press { Press::chord(c) }
/// The board in one of the states, built afresh each time.
fn state(w: &World, what: &str, ids: &[String]) -> Board {
    let sel = match what { "failed" => &ids[1], "ready" => &ids[2], "mine" => &ids[3], _ => &ids[0] };
    let mut b = open(&w.root, 40); b.s.side = false; b.s.sel = sel.clone(); b.load();
    match what {
        "draft away" => { let typed: Vec<Press> = "words".chars().map(Press::char).collect(); keys(&mut b, &typed); keys(&mut b, &[ch("escape")]); }
        "chat hidden" => { keys(&mut b, &[Press::char(' '), ch("alt+c")]); }
        "archive undo" => { b.s.archive_undo = b.s.current().cloned(); }
        "project's row" => { keys(&mut b, &[ch("alt+s")]); b.s.sel = format!("{}repo\t\tproj", sw::board::update::heads::HEAD); }
        "held" => { b.s.held = Some(Held { columns: 80, rows: 24, room: (80, 24), by: vec![(4242, 0)], known: true }); }
        _ => {}
    }
    b
}
/// What a press did: its jobs and effects, the message it left, the question it asks.
fn did(b: &Board, fx: Vec<Effect>) -> (Vec<Effect>, String, Option<String>) { (fx, b.s.msg.clone(), b.s.ask.as_ref().map(|a| a.q.clone())) }

#[test]
fn a_menu_line_does_what_its_key_does_in_every_state() {
    let w = world();
    let ids = vec![w.add("To do"), w.add("Failed"), w.add("Ready"), w.add("Mine")];
    put(&ids[1], json!({ "stage": "failed", "state": "error", "agent": "claude", "failure": { "title": "Check failed", "detail": "x", "agentCanFix": true, "next": "Fix it." } }));
    put(&ids[2], json!({ "stage": "approval", "state": "blocked", "kind": "permission", "agent": "claude", "review": { "text": "Good.", "verdict": "pass" } }));
    put(&ids[3], json!({ "stage": "progress", "state": "working" }));
    let mut checked = 0;
    for what in ["to do", "failed", "ready", "mine", "draft away", "chat hidden", "archive undo", "project's row", "held"] {
        let lines: Vec<(K, bool)> = items(&state(&w, what, &ids).s).into_iter().map(|i| (i.id, i.mine)).collect();
        for (n, (k, mine)) in lines.into_iter().enumerate() {
            if mine || k == K::Close { continue; } // yours opens your settings; close takes a second press either way
            let mut by_key = state(&w, what, &ids);
            let fx = keys(&mut by_key, &[ch(&chord(k))]);
            let by_key = did(&by_key, fx);
            let mut by_menu = state(&w, what, &ids);
            keys(&mut by_menu, &[Press::char('?')]);
            by_menu.s.menu.as_mut().unwrap().at = n as i64;
            let fx = keys(&mut by_menu, &[ch("enter")]);
            assert_eq!(did(&by_menu, fx), by_key, "{what}: {}", entry(k).name);
            checked += 1;
        }
    }
    assert!(checked > 60, "{checked}");
}

#[test]
fn a_key_that_shares_the_text_boxs_chord_acts_only_where_it_has_a_line() {
    let w = world();
    let ids = vec![w.add("To do")];
    for (what, frees) in [("to do", false), ("held", true)] {
        let mut b = state(&w, what, &ids);
        assert_eq!(items(&b.s).iter().any(|i| i.id == K::Free), frees, "{what}");
        let fx = keys(&mut b, &[ch(&chord(K::Free))]);
        assert_eq!(fx.iter().any(|e| matches!(e, Effect::Run(sw::board::job::Job::FreeSize { .. }))), frees, "{what}");
    }
}

#[test]
fn the_web_boards_more_list_is_the_terminals_less_what_the_page_shows_otherwise() {
    let w = world();
    let id = w.add("To do"); w.add("Other");
    let page = web(&w, "pick", json!({ "id": id }));
    let b = state(&w, "to do", &[id]);
    let terminal: Vec<String> = items(&b.s).into_iter().filter(|i| !i.mine && entry(i.id).web.is_some() && !["yes", "sendBack"].contains(&entry(i.id).name) && !sw::webui::model::side::TERMINAL_ONLY.contains(&entry(i.id).name)).map(|i| entry(i.id).name.to_string()).collect();
    assert_eq!(page.arr("menu").iter().map(|m| m.t("id")).collect::<Vec<_>>(), terminal);
}
