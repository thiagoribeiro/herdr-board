//! The board kept open (board.keepOpen): one the keeper saw running that crashed or whose tab closed is opened again
//! behind, once, never twice; closed on purpose, or with the setting off, or as the popup, it stays closed; failures
//! back off; and the keeper's pass runs at most every three seconds, one at a time.
use super::{boards, focus, herdr, set_env};
use crate::common;
use common::board::open;
use common::*;
use serde_json::json;
use sw::board::run::{ensure::PANE_LABEL, keep::{keep, wait}, place::{arrive, depart}};
use sw::json::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A board running in pane w1:p5: its note, by this process, and its pane in herdr.
fn running(w: &World) {
    let root = w.root_str();
    w.patch(|s| { s["panes"].as_array_mut().unwrap().push(json!({ "pane_id": "w1:p5", "workspace_id": "w1", "tab_id": "w1:t5", "terminal_id": "term_5", "cwd": root, "agent": null, "label": PANE_LABEL, "board": true, "focused": false })); s["tabs"].as_array_mut().unwrap().push(json!({ "tab_id": "w1:t5", "workspace_id": "w1", "label": "board" })); });
    sw::store::files::write_json(&sw::store::files::data_dir().join("board-pane-default.json"), &json!({ "pane": "w1:p5", "pid": std::process::id() })).unwrap();
}
/// It crashed and its tab went with it.
fn gone(w: &World) {
    let _ = std::fs::remove_file(sw::store::files::data_dir().join("board-pane-default.json"));
    w.patch(|s| { s["panes"].as_array_mut().unwrap().retain(|p| p.s("label") != PANE_LABEL); s["tabs"].as_array_mut().unwrap().retain(|t| t.s("tab_id") != "w1:t5"); });
}

#[test]
fn a_board_the_keeper_saw_that_crashed_is_opened_again_behind_once_and_never_one_it_never_saw() {
    let w = world();
    herdr(&w);
    keep(&w.socket);
    assert!(boards(&w).is_empty(), "never seen this session: herdr's start's to open");
    running(&w);
    keep(&w.socket);
    gone(&w);
    let seen = focus(&w).len();
    keep(&w.socket);
    assert_eq!(boards(&w).len(), 1, "opened again");
    assert_eq!(focus(&w).last().map(String::as_str), Some("tab w1:t1"), "the keyboard back where it was: {:?}", &focus(&w)[seen..]);
    // Again before the board has said where it runs, and again after the back-off: still the one board.
    keep(&w.socket);
    sw::clock::advance(wait(1));
    keep(&w.socket);
    assert_eq!(boards(&w).len(), 1, "never a second one");
}

#[test]
fn closed_with_its_own_key_it_stays_closed_until_a_board_opens_again_and_another_boards_close_writes_nothing() {
    let w = world();
    herdr(&w);
    set_env(&[("HERDR_ENV", "1"), ("HERDR_PANE_ID", "w1:p5")]);
    running(&w);
    keep(&w.socket);
    arrive();
    depart(true);
    gone(&w);
    keep(&w.socket);
    assert!(boards(&w).is_empty(), "you closed it");
    arrive(); // a board opened again: kept from now on
    gone(&w);
    keep(&w.socket);
    assert_eq!(boards(&w).len(), 1);
    // Another board's note: this one closing by hand marks nothing.
    gone(&w);
    sw::store::files::write_json(&sw::store::files::data_dir().join("board-pane-default.json"), &json!({ "pane": "w1:p5", "pid": 1 })).unwrap();
    depart(true);
    assert!(!sw::store::files::data_dir().join("board-closed-default.json").exists());
    set_env(&[]);
}

#[test]
fn with_the_setting_off_or_the_popup_nothing_is_opened() {
    for settings in [json!({ "board.keepOpen": false }), json!({ "board.open": "popup" })] {
        let w = world_with(Opts { settings: settings.clone(), ..Default::default() });
        herdr(&w);
        running(&w);
        keep(&w.socket);
        gone(&w);
        keep(&w.socket);
        assert!(boards(&w).is_empty(), "{settings}");
    }
}

#[test]
fn failures_back_off_up_to_five_minutes() {
    assert_eq!((wait(0), wait(1), wait(3)), (5000, 10000, 40000));
    assert_eq!(wait(6), 300_000);
    assert_eq!(wait(60), 300_000, "no overflow");
    assert_eq!(wait(u32::MAX), 300_000);
}

#[test]
fn only_the_second_close_press_is_closing_by_hand() {
    let w = world();
    let mut b = open(&w.root, 30);
    b.press(&["ctrl+c"]);
    assert!(!b.s.by_hand && !b.closed);
    b.press(&["ctrl+c"]);
    assert!(b.s.by_hand && b.closed);
}

static CALLS: AtomicUsize = AtomicUsize::new(0);
fn count(_: &str) { CALLS.fetch_add(1, Ordering::SeqCst); }

#[test]
fn the_keepers_pass_runs_every_three_seconds_and_one_at_a_time() {
    let w = world();
    let sockets = vec![w.socket.clone()];
    let n = || CALLS.load(Ordering::SeqCst);
    let start = n();
    sw::keeper::keep_pass(&sockets, count);
    assert_eq!(n(), start + 1);
    sw::keeper::keep_pass(&sockets, count);
    assert_eq!(n(), start + 1, "not yet: three seconds");
    sw::clock::advance(3000);
    sw::keeper::keep_pass(&sockets, count);
    assert_eq!(n(), start + 2);
    // A pass still running: the next gives way.
    sw::clock::advance(3000);
    assert!(!sw::keeper::keeping(true));
    sw::keeper::keep_pass(&sockets, count);
    assert_eq!(n(), start + 2);
    sw::keeper::keeping(false);
    // The real step, handed in: a board seen and gone is opened again on the first pass.
    herdr(&w);
    running(&w);
    keep(&w.socket);
    gone(&w);
    sw::clock::advance(3000);
    sw::keeper::keep_pass(&sockets, keep);
    assert_eq!(boards(&w).len(), 1);
}
