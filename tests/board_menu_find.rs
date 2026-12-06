//! The ? menu finds: typed words leave only the lines that hold them, nothing fires while you type, enter after a word
//! runs nothing until a line is picked, esc clears the words and then closes; the commands wrap in a narrow window and
//! are never cut; the wheel moves over the found lines only; your own chords show in the menu and the hints, and the
//! arrows and enter move and pick by your chord and the built-in one; a command is shown only where it works from here.
use crate::common;
use common::board::{open, Board};
use common::*;
use serde_json::json;
use sw::actions::settings::{settings_command, Where};
use sw::board::job::Job;
use sw::board::keys::{built_in, is, key_name, Press, K};
use sw::board::update::menu::{items, words};
use sw::board::update::{resolve::fill, update, Effect, Event};
use sw::json::*;

fn put(id: &str, v: serde_json::Value) { sw::store::tasks::update(id, |t| { for (k, x) in v.as_object().unwrap() { t.put(k, x.clone()); } Ok(sw::store::tasks::Change::Write) }).unwrap(); }
fn ids(b: &Board) -> Vec<K> { items(&b.s).into_iter().map(|i| i.id).collect() }
fn set_keys(v: &str) { settings_command("set", &["set".into(), "board.keys".into()], &Where { task: None, repo: None, automation: None, coord: None }, Some(json!(v))).map_err(|e| e.msg).unwrap(); }
fn on(w: &World, id: &str) -> Board { let mut b = open(&w.root, 60); b.s.side = false; b.s.sel = id.into(); b.load(); b }

#[test]
fn typing_finds_lines_and_fires_nothing_enter_waits_for_a_pick_esc_clears_then_closes() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let id = w.add("Add a greeting"); w.add("Another one");
    let mut b = on(&w, &id);
    b.press(&["?"]);
    let all = items(&b.s).len();
    b.typed("arch");
    let found = items(&b.s);
    assert!(!found.is_empty() && found.len() < all, "{found:?}");
    assert!(found.iter().all(|i| format!("{} {} {}", i.label, i.key, i.cli.clone().unwrap_or_default()).to_lowercase().contains("arch")), "{found:?}");
    assert_eq!((b.s.value(), b.s.sel.as_str(), sw::store::tasks::list(Default::default()).len()), (String::new(), id.as_str(), 2), "nothing typed in the box, nothing moved, nothing made");
    assert!(b.text().contains("find: arch▏") && !b.text().contains("on a row"), "the words in the title, no legend: {}", b.text());
    b.press(&["enter"]);
    assert!(b.s.menu.is_some() && !task(&id).b("archivedAt"), "enter after typing picks nothing");
    b.press(&["backspace"]); assert_eq!(words(&b.s), "arc"); assert!(items(&b.s).len() >= found.len(), "fewer words, as many lines or more");
    b.press(&["esc"]); assert!(b.s.menu.is_some() && words(&b.s).is_empty(), "esc clears the words first");
    b.press(&["esc"]); assert!(b.s.menu.is_none(), "then closes");
    b.press(&["?"]); b.typed("a?"); assert_eq!(words(&b.s), "a?", "a ? after a word is typed");
    b.press(&["ctrl+c"]); assert!(b.s.menu.is_none(), "the close key closes it, words or not");
    b.press(&["?"]); b.typed("zzzq"); assert!(items(&b.s).is_empty() && b.text().contains("nothing matches"), "{}", b.text());
    b.press(&["esc", "?"]); assert!(b.s.menu.is_none(), "? with nothing typed closes it");
    // A line picked after finding does what its key does.
    b.press(&["?"]); b.typed("archive this"); b.press(&["down", "enter"]);
    assert!(task(&id).b("archivedAt") && b.s.menu.is_none());
}

#[test]
fn in_a_narrow_window_the_commands_wrap_and_are_never_cut_and_the_title_fits() {
    let w = world();
    let id = w.add("Add a greeting");
    let mut b = on(&w, &id);
    b.press(&["?"]);
    let lines = b.screen(40);
    assert!(lines.iter().all(|l| sw::text::width(l) <= 40), "{lines:#?}");
    let whole = lines.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(whole.contains(&format!("herdr-cooker delegate {id}")), "{whole}");
    b.typed("put an agent on");
    let lines = b.screen(30);
    assert!(sw::text::width(&lines[0]) <= 30 && lines[0].contains("find:"), "{:?}", lines[0]);
}

#[test]
fn the_wheel_moves_over_the_found_lines_only() {
    let w = world();
    let id = w.add("Add a greeting");
    let mut b = on(&w, &id);
    b.press(&["?"]); b.typed("archive");
    let n = items(&b.s).len() as i64;
    for _ in 0..6 { update(&mut b.s, Event::Wheel { x: 2, y: 3, by: 1 }); }
    assert_eq!(b.s.menu.as_ref().unwrap().at, n - 1, "it stops on the last found line");
}

#[test]
fn your_own_chords_show_in_the_menu_and_the_hints_and_finding_by_the_chord_finds_the_line() {
    let w = world();
    let id = w.add("Add a greeting");
    put(&id, json!({ "stage": "failed", "state": "error", "agent": "claude", "failure": { "title": "Check failed", "detail": "x", "agentCanFix": false, "next": "Look at it." } }));
    set_keys("archive=ctrl+g, yes=ctrl+y");
    let mut b = on(&w, &id);
    let hints = b.screen(120).last().cloned().unwrap_or_default();
    assert!(hints.contains("ctrl+y retry the failed step") && !hints.contains("ctrl+l"), "{hints}");
    b.press(&["?"]);
    assert!(regex::Regex::new(r"ctrl\+y +yes: retry the failed step").unwrap().is_match(&b.text()), "{}", b.text());
    b.typed("ctrl+g");
    assert_eq!(items(&b.s).iter().map(|i| i.label.clone()).collect::<Vec<_>>(), vec!["archive this task".to_string()]);
}

#[test]
fn the_arrows_and_enter_move_by_your_chord_and_the_built_in_one_and_letters_are_typed() {
    let w = world();
    let id = w.add("Add a greeting");
    set_keys("up=ctrl+y, down=ctrl+b");
    assert!(built_in(&Press::chord("up"), K::Up) && !is(&Press::chord("up"), K::Up) && is(&Press::chord("ctrl+y"), K::Up), "the built-in chord is still known while yours replaces it");
    let mut b = on(&w, &id);
    b.press(&["?"]); b.typed("a");
    let at = |b: &Board| b.s.menu.as_ref().unwrap().at;
    b.press(&["ctrl+b", "ctrl+b"]); assert_eq!((at(&b), words(&b.s)), (1, "a".to_string()));
    b.press(&["ctrl+y"]); assert_eq!(at(&b), 0);
    b.press(&["down"]); assert_eq!(at(&b), 1, "the arrows too");
    b.press(&["up"]); assert_eq!(at(&b), 0);
    b.press(&["j", "k"]); assert_eq!(words(&b.s), "ajk", "letters are words");
    b.press(&["backspace", "backspace"]);
    let first = items(&b.s)[0].id;
    b.press(&["down", "enter"]);
    assert!(b.s.menu.is_none(), "enter runs the picked line ({first:?})");
}

#[test]
fn a_command_is_shown_only_where_it_works_from_here_and_the_key_does_the_same_there() {
    let w = world();
    let id = w.add("Add a greeting");
    let b = on(&w, &id);
    let local = task(&id);
    let far = obj(json!({ "id": "vm-b|proj/9", "rid": "proj/9", "host": "vm-b", "stage": "todo", "state": "idle", "title": "Far" }));
    let both = |k: K, case: &str| (fill(&b.s, k, case, Some(&local)), fill(&b.s, k, case, Some(&far)));
    let some = |x: &str| Some(x.to_string());
    assert_eq!(both(K::Archive, "archive"), (some(&format!("herdr-cooker archive {id}")), some("herdr-cooker archive vm-b:proj/9")));
    assert_eq!(both(K::Delegate, "task"), (some(&format!("herdr-cooker delegate {id}")), some("herdr-cooker delegate vm-b:proj/9")));
    assert_eq!(both(K::Pin, "pin"), (some(&format!("herdr-cooker pin {id}")), some("herdr-cooker pin vm-b:proj/9")));
    assert_eq!(both(K::Stop, "remove"), (some(&format!("herdr-cooker clear {id}")), None), "clear does not reach another machine");
    assert_eq!(both(K::Settings, "task"), (some(&format!("herdr-cooker show {id}")), None));
    assert_eq!(both(K::ArchiveView, "open"), (some("herdr-cooker list --archived"), None));
    // The key does the same: here a job of this machine, there the same verb sent to that machine.
    let mut s = on(&w, &id).s;
    for (r, want) in [(&local, "local"), (&far, "archive")] {
        let mut fx = vec![];
        sw::board::update::actions::archive_selected(&mut s, r, &mut fx);
        let got = fx.iter().find_map(|e| match e { Effect::Run(Job::Far { action, .. }) => Some(action.clone()), Effect::Run(Job::Archive { .. }) => Some("local".into()), _ => None });
        assert_eq!(got.as_deref(), Some(want));
    }
}

#[test]
fn behind_main_has_no_yes_line_nor_hint_and_its_key_says_why_undo_shows_after_an_archive() {
    let w = world();
    let id = w.add("Add a greeting"); let other = w.add("Other"); let third = w.add("Third");
    put(&id, json!({ "stage": "approval", "state": "blocked", "kind": "permission", "agent": "claude", "syncBlocked": { "why": "a conflict in f.txt" } }));
    let mut b = on(&w, &id);
    assert!(!ids(&b).contains(&K::Yes));
    assert!(!b.screen(120).last().unwrap().contains(&key_name("yes")));
    b.press(&["ctrl+l"]); assert!(b.s.msg.starts_with("Behind main"), "{}", b.s.msg);
    assert!(!ids(&b).contains(&K::Undo));
    let mut o = on(&w, &other);
    o.press(&["ctrl+a"]);
    assert!(ids(&o).contains(&K::Undo), "{:?}", ids(&o));
    // A task to do with no agent: nothing for the chat's key to show.
    o.s.sel = third.clone(); o.load(); o.press(&["space"]);
    assert!(!ids(&o).contains(&K::ChatMessage) && !o.screen(120).last().unwrap().contains(&key_name("chatMessage")));
}

#[test]
fn a_new_line_is_never_typed_into_the_words() {
    let w = world();
    let id = w.add("Add a greeting");
    let mut b = on(&w, &id);
    b.press(&["?"]); b.typed("arch"); b.press(&["shift+enter"]); b.typed("x");
    assert_eq!(words(&b.s), "archx");
    assert!(b.text().lines().next().unwrap().contains("find: archx▏"));
}
