//! Going into a task's agent in one action and coming back to the board as it was: enter with nothing in the box and a
//! click on any task open its active session (the reviewer's while it is under review, also from another machine's
//! door), and nothing else does; the popup that closed to open it reopens on the same row and scroll, once; the cards
//! hide the chat while the list keeps its own; your own chords; the filter kept by its name.
use crate::common;
use common::board::{open, open_with, Board};
use common::*;
use serde_json::{json, Value};
use sw::board::state::Ctx;
use sw::board::theme::Theme;
use sw::board::update::{update, Event};
use sw::json::*;
use sw::store::tasks::{update as save, Change};

/// The board in a herdr window (after the world is made: it starts outside one).
fn in_herdr() { unsafe { std::env::set_var("HERDR_ENV", "1") } }
fn focused(w: &World) -> Vec<String> { w.state().arr("focus").iter().map(text).collect() }
fn working(w: &World, title: &str) -> String {
    w.script(json!({ "worker": [{ "status": "working", "screen": "● Editing\n" }] }));
    let id = w.add(title); delegate(&id); settle(&id); id
}
fn on(w: &World, id: &str) -> Board { let mut b = open(&w.root, 40); b.s.side = false; b.s.sel = id.into(); b.load(); b }
fn set_keys(v: &str) { use sw::actions::settings::{settings_command, Where}; settings_command("set", &["set".into(), "board.keys".into()], &Where { task: None, repo: None, automation: None, coord: None }, Some(json!(v))).map_err(|e| e.msg).unwrap(); }

#[test]
fn enter_with_nothing_in_the_box_goes_into_the_tasks_agent_and_nothing_else_does() {
    let w = world();
    in_herdr();
    let id = working(&w, "Live one");
    let pane = task(&id).at("link").t("pane");
    let mut b = on(&w, &id);
    b.press(&["enter"]);
    assert_eq!(focused(&w), vec![format!("agent {pane}")], "one enter: into its agent");
    assert!(!b.closed && b.s.sel == id, "the board in a tab stays as it was");
    // A space typed, find, the menu: enter does what it does there, and opens nothing.
    b.s.input.set_text("  "); b.press(&["enter"]); assert_eq!(focused(&w).len(), 1, "spaces are something in the box"); b.s.input.set_text("");
    b.press(&["ctrl+f"]); b.press(&["enter"]); assert_eq!(focused(&w).len(), 1, "enter keeps the filter");
    b.press(&["?", "enter", "esc"]); assert_eq!(focused(&w).len(), 1, "enter in the menu picks nothing unpicked");
    // A task with no agent: enter does what it always did; an archived one is read-only.
    let todo = w.add("Not started");
    let mut b = on(&w, &todo); b.press(&["enter"]); assert_eq!(focused(&w).len(), 1);
    sw::actions::talk::stop(&id).unwrap(); sw::actions::archive::archive(&id).unwrap();
    let mut b = open(&w.root, 40); b.press(&["alt+a"]); b.s.sel = id.clone(); b.load(); b.press(&["enter"]);
    assert_eq!(focused(&w).len(), 1, "an archived task gets no session");
}

#[test]
fn a_click_on_another_task_goes_into_its_agent_in_one_click_on_any_line_of_its_card() {
    let w = world();
    in_herdr();
    let (a, c) = (working(&w, "First"), working(&w, "Second"));
    let mut b = on(&w, &a);
    b.press(&["alt+v"]); b.lines();
    let (top, _) = b.s.list_at.unwrap();
    let last = b.s.list_ids.iter().rposition(|x| *x == c).unwrap();
    let fx = update(&mut b.s, Event::Click { x: 5, y: (top + last) as u16 }); b.run(fx);
    assert_eq!(b.s.sel, c);
    assert_eq!(focused(&w), vec![format!("agent {}", task(&c).at("link").s("pane"))]);
    // With words in the box a click selects nothing and opens nothing.
    b.typed("draft"); let fx = update(&mut b.s, Event::Click { x: 5, y: top as u16 }); b.run(fx);
    assert_eq!(focused(&w).len(), 1);
}

#[test]
fn under_review_it_goes_into_the_reviewer_never_the_worker_and_a_reviewer_gone_is_said_so() {
    let w = world();
    in_herdr();
    let (id, other) = (working(&w, "Reviewed"), working(&w, "Holds the reviewer's pane"));
    let rev = w.pane_of(&task(&other));
    let review = |term: &str| { let (p, t) = (rev.t("pane_id"), term.to_string()); save(&id, |x| { x.put("stage", "reviewing"); x.obj_mut("link").put("reviewer", json!({ "pane": p, "terminal": t, "kind": "claude" })); Ok(Change::Write) }).unwrap(); };
    review(rev.s("terminal_id"));
    let mut b = on(&w, &id);
    b.press(&["enter"]);
    assert_eq!(focused(&w), vec![format!("agent {}", rev.s("pane_id"))], "the reviewer's pane");
    // Another machine going into it asks this machine's door: the reviewer's pane too.
    let a = sw::remote::door("do", &json!({ "action": "reopen", "id": id })).unwrap();
    assert_eq!(a.t("pane"), rev.t("pane_id"));
    // Its pane now holds another terminal: nothing is put in front, the worker least of all, and the board says why.
    review("term_gone");
    b.press(&["alt+o"]);
    assert_eq!(focused(&w).len(), 1, "{:?}", focused(&w));
    assert!(b.s.msg.contains("reviewer's terminal is gone"), "{}", b.s.msg);
    assert!(!sw::remote::door("do", &json!({ "action": "reopen", "id": id })).map(|a| a.b("ok")).unwrap_or(false));
    // A review comparing attempts: the parent has no agent pane of its own, only its reviewer's.
    review(rev.s("terminal_id"));
    save(&id, |x| { x.obj_mut("link").del("pane"); Ok(Change::Write) }).unwrap();
    let (mut b, before) = (on(&w, &id), focused(&w).len());
    b.press(&["enter"]);
    assert_eq!(focused(&w)[before..], [format!("agent {}", rev.s("pane_id"))], "this enter put it in front: {}", b.s.msg);
    assert_eq!(sw::remote::door("do", &json!({ "action": "reopen", "id": id })).unwrap().t("pane"), rev.t("pane_id"));
    // The link a comparison writes has no terminal, only the name its reviewer was started with: whatever else runs in
    // that pane now is never put in front, from here or from another machine.
    let named = |name: &str| { let (p, n) = (rev.t("pane_id"), name.to_string()); save(&id, |x| { x.obj_mut("link").put("reviewer", json!({ "pane": p, "agent": n, "kind": "claude" })); Ok(Change::Write) }).unwrap(); };
    named(rev.at("agent").s("name"));
    let before = focused(&w).len(); b.press(&["enter"]); assert_eq!(focused(&w).len(), before + 1, "{}", b.s.msg);
    named("sw-proj-1-pick");
    let before = focused(&w).len(); b.press(&["enter"]);
    assert_eq!(focused(&w).len(), before, "another agent in the comparison's pane");
    assert!(b.s.msg.contains("reviewer's terminal is gone"), "{}", b.s.msg);
    assert!(sw::remote::door("do", &json!({ "action": "reopen", "id": id, "focus": true })).is_err() && focused(&w).len() == before);
    named(rev.at("agent").s("name"));
    // The chat, the card and the opener read one rule of whose session it is.
    assert_eq!((sw::flow::talk::talker(&task(&id)), sw::shown::session::on_it(&task(&id), String::new).t("role")), ("reviewer", "reviewer".to_string()));
}

#[test]
fn a_worker_pane_that_now_holds_another_terminal_is_never_put_in_front() {
    let w = world();
    in_herdr();
    let id = working(&w, "Mine");
    let pane = task(&id).at("link").t("pane");
    // herdr handed the pane's id to another task's agent: a terminal this task was never seen in.
    save(&id, |x| { x.put("terms", json!(["term_original"])); x.obj_mut("link").put("terminal", "term_original"); Ok(Change::Write) }).unwrap();
    w.patch(|st| for p in st["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["terminal_id"] = json!("term_replacement"); p["agent"]["name"] = json!("another-task"); } });
    let mut b = on(&w, &id);
    b.press(&["enter"]);
    assert!(focused(&w).is_empty(), "{:?}", focused(&w));
    assert!(b.s.msg.contains("now holds another agent"), "{}", b.s.msg);
    // Its pane gone, and its space's root now another task's agent: refused, and never saved as its own.
    let link = task(&id).at("link").clone();
    w.patch(|st| for p in st["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["pane_id"] = json!(format!("{pane}x")); } });
    b.press(&["enter"]);
    assert!(focused(&w).is_empty(), "{:?}", focused(&w));
    assert!(b.s.msg.contains("Its space now holds another agent"), "{}", b.s.msg);
    assert_eq!(task(&id).at("link"), &link, "the task's own link is as it was");
}

#[test]
fn the_popup_that_went_into_an_agent_reopens_on_the_same_row_and_scroll_once() {
    let w = world();
    in_herdr();
    // Tasks that need you stand above the working one: it is far down the list.
    for n in 0..30 { let f = w.add(&format!("Filler {n}")); sw::actions::filing::report(&f, sw::actions::filing::Report { state: "blocked".into(), msg: "which?".into(), ..Default::default() }).unwrap(); }
    let id = working(&w, "Deep down");
    let mut b = open_with(&w.root, 24, true); b.s.side = false; b.s.all_done = true;
    b.s.sel = id.clone(); b.load(); b.lines();
    let top = b.s.top;
    assert!(top > 0, "scrolled: {}", b.text());
    b.press(&["enter"]);
    assert!(b.closed, "the popup closes to go into the agent");
    let start = || sw::board::run::start::view(Ctx { cwd: w.root_str(), popup: true, ..Default::default() }, &w.root);
    let mut s = start();
    assert_eq!((s.sel.clone(), s.top), (id.clone(), top), "the row and the scroll it left");
    // Drawn before its first look at herdr, the chat's box may take a line or two: the list scrolls only that much.
    sw::board::view::screen(&mut s, &Theme::default_dark(true), 120, 24);
    assert!(s.list_ids.contains(&id) && s.top.abs_diff(top) <= 2, "{} for {top}", s.top);
    // Once: the next popup opens as it always does, on the top row.
    let again = start();
    assert_ne!(again.sel, id);
    // A board in a tab leaves no mark, and the task gone by the time it comes back gives way to the first row.
    let mut tab = on(&w, &id); tab.press(&["enter"]); assert!(!tab.closed);
    let mut b = open_with(&w.root, 24, true); b.s.sel = id.clone(); b.load(); b.press(&["enter"]);
    // Done by the time it comes back, shown among every done task as it was then: still selected and shown.
    save(&id, |x| { x.put("stage", "done"); x.put("state", "done"); Ok(Change::Write) }).unwrap();
    let mut b = open_with(&w.root, 24, true); b.press(&["alt+d"]); b.s.sel = id.clone(); b.load(); sw::board::run::prefs::save(&b.s);
    let mut p: Value = serde_json::from_str(&std::fs::read_to_string(sw::board::run::prefs::file(true)).unwrap()).unwrap();
    p["backTo"] = json!(true); std::fs::write(sw::board::run::prefs::file(true), p.to_string()).unwrap();
    let s = start();
    assert!(s.all_done && s.sel == id && s.rows.iter().any(|r| matches!(r, sw::board::state::Row::Rec(x) if x.s("id") == id)), "{}", s.sel);
    let mut b = open_with(&w.root, 24, true); b.s.sel = id.clone(); b.load(); b.s.back_to = true; sw::board::run::prefs::save(&b.s);
    sw::actions::archive::clear(&id).unwrap();
    let mut s = start(); sw::board::view::screen(&mut s, &Theme::default_dark(true), 120, 24);
    assert!(s.items.iter().any(|r| r.s("id") == s.sel) || s.sel.starts_with("head"), "a row that is there: {}", s.sel);
}

#[test]
fn the_cards_hide_the_chat_the_list_keeps_its_own_and_both_come_back_as_left() {
    let w = world();
    let id = w.add("A task");
    let mut b = common::board::open_first(&w.root, 40); b.s.side = false; b.s.sel = id.clone(); b.load();
    assert!(b.s.cards && !b.s.chat_open, "a first board shows the cards, with the chat hidden");
    b.press(&["alt+v"]); assert!(!b.s.cards && b.s.chat_open, "the list's chat, open");
    b.press(&["alt+v"]); assert!(b.s.cards && !b.s.chat_open, "the cards start with the chat hidden");
    b.press(&["alt+v"]); assert!(!b.s.cards && b.s.chat_open, "the list's chat as it was");
    // A chat closed on the list is never opened by the way back.
    b.press(&["alt+c"]); assert!(!b.s.chat_open);
    b.press(&["alt+v", "alt+v"]); assert!(!b.s.chat_open);
    // Talking to a task in the cards shows its chat; the view and both chats are kept for the next board.
    b.press(&["alt+c", "alt+v", "space"]); assert!(b.s.cards && b.s.chat_open && b.s.reply);
    sw::board::run::prefs::save(&b.s); // the board closing
    let again = on(&w, &id);
    assert!(again.s.cards && again.s.chat_open);
    let mut again = again; again.press(&["space", "alt+v"]); assert!(!again.s.cards && again.s.chat_open, "the list's own chat, open");
}

#[test]
fn your_own_chords_move_the_cards_and_the_open_key_and_the_filter_is_kept_by_its_name() {
    let w = world();
    in_herdr();
    let id = working(&w, "Live one");
    set_keys("cards=alt+b open=ctrl+g");
    let mut b = on(&w, &id);
    b.press(&["alt+v"]); assert!(!b.s.cards, "the old chord does nothing");
    b.press(&["alt+b"]); assert!(b.s.cards);
    assert!(b.text().contains("next ctrl+g open this task's agent"), "{}", b.text());
    b.press(&["ctrl+g"]); b.press(&["enter"]);
    assert_eq!(focused(&w).len(), 2, "your open key and enter both go in");
    // An older version's filter, saved by its place in a row of nine: the same filter in the row of ten.
    let view = sw::board::run::prefs::file(false);
    for (old, now) in [(2, "Needs you"), (3, "Working"), (4, "Review"), (8, "Pinned")] {
        let mut p: Value = serde_json::from_str(&std::fs::read_to_string(&view).unwrap()).unwrap();
        p["show"] = json!(old); std::fs::write(&view, p.to_string()).unwrap();
        let b = open(&w.root, 40);
        assert_eq!(sw::board::update::shows::SHOWS[b.s.show].0, now, "{old}");
    }
}
