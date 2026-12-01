//! One decision for whether a key does something now (update/applies.rs): in every state below, the ? menu has a line
//! for a key exactly when `line` says so; a key acts exactly when `on` says so, the two that share the text box's chords
//! giving way to it otherwise; and the web board's More list is the terminal's, less what the page shows another way.
use crate::common;
use common::board::{open, web, Board};
use common::*;
use serde_json::json;
use sw::board::job::Job;
use sw::board::keys::{entry, KEYS, K};
use sw::board::state::Held;
use sw::board::update::{applies::{line, on}, menu::items, update, Effect, Event};
use sw::json::*;

fn put(id: &str, v: serde_json::Value) { sw::store::tasks::update(id, |t| { for (k, x) in v.as_object().unwrap() { t.put(k, x.clone()); } Ok(sw::store::tasks::Change::Write) }).unwrap(); }
fn board(w: &World, sel: &str) -> Board { let mut b = open(&w.root, 40); b.s.side = false; b.s.sel = sel.into(); b.load(); b }
/// The menu's keys, and the keys `line` gives a line, in the menu's order.
fn both(b: &Board) -> (Vec<K>, Vec<K>) {
    let r = b.s.current().cloned();
    let want = KEYS.iter().filter(|k| matches!(k.group, Some("ctrl") | Some("alt")) && line(&b.s, k.id, r.as_ref()).is_some()).map(|k| k.id).collect();
    (items(&b.s).into_iter().filter(|i| !i.mine).map(|i| i.id).collect(), want)
}

#[test]
fn the_menu_and_the_keys_read_one_decision_in_every_state() {
    let w = world();
    let todo = w.add("To do"); let failed = w.add("Failed"); let ready = w.add("Ready"); let mine = w.add("Mine"); let gone = w.add("Gone");
    put(&failed, json!({ "stage": "failed", "state": "error", "agent": "claude", "failure": { "title": "Check failed", "detail": "x", "agentCanFix": true, "next": "Fix it." } }));
    put(&ready, json!({ "stage": "approval", "state": "blocked", "kind": "permission", "agent": "claude", "review": { "text": "Good.", "verdict": "pass" } }));
    put(&mine, json!({ "stage": "progress", "state": "working" }));
    let mut states: Vec<(String, Board)> = [&todo, &failed, &ready, &mine].iter().map(|id| (id.to_string(), board(&w, id))).collect();
    // Archived, with its undo; a draft put away; the chat hidden; grouped by repo on the project's row; held by a viewer.
    let mut b = board(&w, &gone); b.press(&["ctrl+a"]); states.push(("archived, undo".into(), b));
    let mut b = board(&w, &todo); b.typed("words"); b.press(&["esc"]); states.push(("draft away".into(), b));
    let mut b = board(&w, &failed); b.press(&["space", "alt+c"]); states.push(("chat hidden".into(), b));
    let mut b = board(&w, &todo); b.press(&["alt+s"]); b.s.sel = format!("{}repo\t\tproj", sw::board::update::heads::HEAD); b.load(); states.push(("project's row".into(), b));
    let mut b = board(&w, &todo); b.s.held = Some(Held { columns: 80, rows: 24, room: (80, 24), by: vec![(4242, 0)], known: true }); states.push(("held".into(), b));
    for (what, b) in states.iter_mut() {
        let (got, want) = both(b);
        assert_eq!(got, want, "{what}");
        let r = b.s.current().cloned();
        for k in KEYS { assert_eq!(on(&b.s, k.id, r.as_ref()), line(&b.s, k.id, r.as_ref()).is_some() || !matches!(k.id, K::NextAttempt | K::Free), "{what}: {}", k.name); }
        // The free key acts only where it applies; elsewhere its chord is the text box's.
        let fx = update(&mut b.s, Event::Key(sw::board::keys::Press::chord(&sw::board::keys::chord(K::Free))));
        let freed = fx.iter().any(|e| matches!(e, Effect::Run(Job::FreeSize { .. })));
        assert_eq!(freed, on(&b.s, K::Free, r.as_ref()), "{what}");
    }
    assert!(states.iter().any(|(_, b)| on(&b.s, K::Free, b.s.current())), "the held board frees");
}

#[test]
fn the_web_boards_more_list_is_the_terminals_less_what_the_page_shows_otherwise() {
    let w = world();
    let id = w.add("To do"); w.add("Other");
    let page = web(&w, "pick", json!({ "id": id }));
    let b = board(&w, &id);
    let terminal: Vec<String> = items(&b.s).into_iter().filter(|i| !i.mine && entry(i.id).web.is_some() && !["yes", "sendBack"].contains(&entry(i.id).name) && !sw::webui::model::side::TERMINAL_ONLY.contains(&entry(i.id).name)).map(|i| entry(i.id).name.to_string()).collect();
    assert_eq!(page.arr("menu").iter().map(|m| m.t("id")).collect::<Vec<_>>(), terminal);
}
