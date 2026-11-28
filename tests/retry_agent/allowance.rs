//! A working agent that ran out of allowance, with nobody on `worker.fallback` to take over, waits for the reset the
//! provider named (said on the row, no failure asking for you), is told to continue by itself one task at a time once it
//! is past, and the notices for both. The clock is moved by hand.
use crate::common;
use chrono::{Local, TimeZone};
use common::*;
use serde_json::{json, Value};
use sw::housekeeping::{housekeeping, Force};
use sw::json::*;
use sw::store::retries::waiting_of;

fn work() -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }) }
fn pass() -> Value { json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right." } }) }
fn local(mo: u32, d: u32, h: u32, m: u32) -> i64 { Local.with_ymd_and_hms(2026, mo, d, h, m, 0).unwrap().timestamp_millis() }
fn sent(w: &World, id: &str) -> Vec<String> { prompts(w, task(id).at("link").s("pane")) }
fn keep(w: &World) { housekeeping(&w.socket, Force::Yes); }
const LIMIT: &str = "claude-weekly-limit-made";

#[test]
fn an_agent_out_of_allowance_waits_for_the_reset_as_working_and_is_told_to_continue_once_it_is_past() {
    let w = cut_world("30,30", json!({}));
    sw::clock::set(Some(local(11, 27, 20, 0)));
    w.script(json!({ "worker": [{ "ends": LIMIT }, work()], "reviewer": [pass()] }));
    let id = w.add("Weekly limit");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("failure").s("title"), waiting_of(&t).map(|w| w.t("reason"))), ("failed", "Out of allowance".into(), Some("allowance".into())), "{}", t.at("failure"));
    assert_eq!(waiting_of(&t).unwrap().i("until"), local(11, 28, 3, 2)); // the reset and a little slack
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("note")), ("working", "Waiting for allowance · resumes 03:02"));
    // nothing asks for you: not the row, not the board's screen
    let mut b = common::board::open(&w.root, 40); b.s.sel = id.clone(); b.load();
    let screen = b.screen(130).join("\n");
    assert!(screen.contains("Waiting for allowance") && !screen.contains("needs you"), "{screen}");
    assert!(screen.contains("Out of allowance"), "{screen}");
    keep(&w);
    assert_eq!(task(&id).at("notice").s("event"), "waiting for allowance");
    // before the time: nothing is sent
    sw::clock::set(Some(local(11, 28, 3, 1)));
    keep(&w);
    assert_eq!(sent(&w, &id).len(), 1);
    // past it: told to continue, as the board's own turn, once
    sw::clock::set(Some(local(11, 28, 3, 3)));
    keep(&w);
    let p = sent(&w, &id);
    assert_eq!(p.len(), 2);
    assert!(p[1].contains("You've hit your weekly limit") && p[1].contains("Continue the task where you left off."), "{}", p[1]);
    assert_eq!((task(&id).at("expectedWake").s("reason"), task(&id).s("stage"), task(&id).b("waiting")), ("allowance".into(), "working".into(), false));
    keep(&w);
    assert_eq!((sent(&w, &id).len(), task(&id).at("notice").t("event")), (2, "resumed".into()));
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert!(!t.b("failure") && !t.b("waiting"));
}

#[test]
fn a_reset_days_away_says_its_date_and_a_reset_already_past_is_held_for_you() {
    let w = cut_world("30", json!({}));
    sw::clock::set(Some(local(11, 20, 1, 0)));
    w.script(json!({ "worker": [{ "ends": LIMIT }, { "ends": LIMIT }] }));
    let id = w.add("Same day");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(row(&id).s("note"), "Waiting for allowance · resumes Nov 28 03:02", "{}", t.at("failure"));
    // the reset named is behind us: nothing to wait for
    sw::clock::set(Some(local(11, 28, 9, 0)));
    let id = w.add("Already past");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), waiting_of(&t).is_none(), row(&id).s("state")), ("failed", true, "error".into()));
    assert!(t.s("msg").starts_with("Agent stopped: You've hit your weekly limit"), "{}", t.s("msg"));
}

#[test]
fn tasks_paused_for_the_same_reset_are_resumed_one_at_a_time() {
    let w = cut_world("30", json!({ "worker.concurrency": 2 }));
    sw::clock::set(Some(local(11, 27, 20, 0)));
    w.script(json!({ "worker": [{ "ends": LIMIT }, { "ends": LIMIT }, work(), work()], "reviewer": [pass(), pass()] }));
    let (a, b) = (w.add("First"), w.add("Second"));
    delegate(&a); delegate(&b);
    settle(&a); settle(&b);
    assert!(waiting_of(&task(&a)).is_some() && waiting_of(&task(&b)).is_some());
    sw::clock::set(Some(local(11, 28, 3, 3)));
    keep(&w);
    let (pa, pb) = (sent(&w, &a).len(), sent(&w, &b).len());
    assert_eq!(pa + pb, 3, "one of them only");
    keep(&w); // the first one's turn has not ended: the other still waits
    assert_eq!(sent(&w, &a).len() + sent(&w, &b).len(), 3);
    let first = if pa == 2 { &a } else { &b };
    let other = if pa == 2 { &b } else { &a };
    settle(first);
    keep(&w);
    assert_eq!(sent(&w, other).len(), 2);
    assert_eq!(settle(other).s("stage"), "approval");
}

#[test]
fn tasks_whose_programs_exited_while_paused_are_still_started_again_one_at_a_time_with_the_resumed_notice() {
    let w = cut_world("30", json!({ "worker.concurrency": 2 }));
    sw::clock::set(Some(local(11, 27, 20, 0)));
    w.script(json!({ "worker": [{ "ends": LIMIT, "exit": true }, { "ends": LIMIT, "exit": true }] }));
    let (a, b) = (w.add("First"), w.add("Second"));
    delegate(&a); delegate(&b);
    settle(&a); settle(&b);
    assert!(waiting_of(&task(&a)).is_some() && waiting_of(&task(&b)).is_some());
    sw::clock::set(Some(local(11, 28, 3, 3)));
    keep(&w);
    keep(&w); // the one started again has not ended its turn: the other still waits, and the first one's notice is sent
    let resumed: Vec<&String> = [&a, &b].into_iter().filter(|id| !task(id).b("waiting")).collect();
    assert_eq!(resumed.len(), 1, "one of them only");
    let t = task(resumed[0]);
    assert_eq!((t.s("stage"), t.at("cutRetry").s("reason"), t.at("notice").s("event")), ("working", "allowance", "resumed"));
    assert_eq!(sw::limits::run::ran_for(&t, sw::clock::now()), 0, "the run starts at the resume: limit.time does not count the pause");
    // its turn ends (the fake gives the restarted program no summary), and a turn you type later is no resume
    let first = resumed[0].clone();
    settle(&first);
    assert!(task(&first).at("cutRetry").is_null(), "{}", task(&first).at("cutRetry"));
    set_status(&w, task(&first).at("link").s("pane"), "working");
    let t = task(&first);
    assert!(t.s("stage") == "working" && !sw::store::retries::resumed_from_allowance(&t), "{} {}", t.s("stage"), t.at("cutRetry"));
    keep(&w);
    assert_ne!(task(&first).at("notice").s("event"), "resumed");
    assert!([&a, &b].into_iter().all(|id| !task(id).b("waiting")), "the other one is resumed now");
}
