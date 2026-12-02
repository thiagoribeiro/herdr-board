//! The cards' view (view/card.rs): each task's row with its project, stage, who is on it, when something was last
//! recorded of it, what it does or asks and the next thing to do, wide and narrow; what is not known said so; every
//! project in one column; bounded cards whose every line is the task's for a click; the compact list in a small list;
//! and no agent or helper asked to draw any of it. Going into a card's agent and coming back: board_cards_navigation.rs.
use crate::common;
use common::fixtures::fixture_rows;
use common::*;
use serde_json::{json, Value};
use sw::board::data::Data;
use sw::board::keys::{key_name, Press};
use sw::board::state::{Ctx, State};
use sw::board::theme::Theme;
use sw::board::update::{list::relist, update, Event};
use sw::json::*;

const NOW: i64 = 1_790_000_000_000;
const MIN: i64 = 60000;
fn board(w: &World, more: Vec<Obj>) -> State {
    let id = w.add("Max length for task titles");
    let mut rows: Vec<Obj> = fixture_rows(&task(&id), NOW).into_iter().map(|(_, r)| r).collect();
    rows.extend(more);
    let items = rows.into_iter().map(std::sync::Arc::new).collect();
    let data = Data { items, loaded: true, session: "default".into(), repo: "proj".into(), repo_root: w.root_str(), ..Default::default() };
    let mut s = State::new(Ctx { cwd: w.root_str(), ..Default::default() }, data);
    s.now = NOW; s.sel = "proj/5".into(); s.all_done = true;
    relist(&mut s);
    update(&mut s, Event::Key(Press::chord(&key_name("cards"))));
    s.now = NOW;
    s
}
fn with(base: &str, more: Value) -> Obj { let mut o = obj(json!({ "agent": "claude", "app": "claude", "at": NOW - MIN, "title": base })); for (k, v) in more.as_object().unwrap() { o.insert(k.clone(), v.clone()); } o }
fn screen(s: &mut State, w: usize, h: usize) -> Vec<String> { sw::board::view::screen(s, &Theme::default_dark(true), w, h).lines.iter().map(|l| l.text().trim_end().to_string()).collect() }
/// The lines in the box of the card whose first line holds `tag`, without the box.
fn card(lines: &[String], tag: &str) -> Vec<String> {
    let at = lines.iter().position(|l| l.contains(&format!(" {tag} "))).unwrap_or_else(|| panic!("no card {tag}:\n{}", lines.join("\n")));
    let end = lines[at..].iter().position(|l| l.contains('╰')).map(|n| at + n).unwrap_or(lines.len());
    lines[at..end].iter().map(|l| { let x = l.trim_start_matches(['▌', ' ']); let x = x.strip_prefix("│ ").unwrap_or(x); x.trim_end().trim_end_matches('│').trim_end().to_string() }).collect()
}
fn when(at: i64) -> String { sw::after::far::clock(at) }

#[test]
fn a_card_says_its_project_stage_who_is_on_it_what_it_does_what_is_next_and_when_it_was_last_updated_wide_and_narrow() {
    let w = world();
    sw::clock::set(Some(NOW));
    let step = NOW - 3 * MIN;
    let mut s = board(&w, vec![with("Teach the parser", json!({ "id": "proj/30", "state": "working", "stage": "working", "msg": "Writing the tests", "stageSince": NOW - 20 * MIN, "steps": [{ "at": step, "msg": "Parser passes" }], "onIt": { "role": "agent", "program": "claude", "model": "opus" } }))]);
    s.sel = "proj/30".into(); relist(&mut s);
    let wide = card(&screen(&mut s, 120, 40), "#30");
    let facts = format!("proj · working · agent claude · opus · updated {}, 3m ago (a step it reported)", when(step));
    assert!(wide[1].trim() == facts, "{wide:?}");
    assert_eq!(wide[2].trim(), "Writing the tests");
    assert_eq!(wide[3].trim(), format!("next {} open this task's agent", key_name("open")));
    assert!(wide[0].ends_with("1m"), "the time stays on its first line: {wide:?}");
    // Narrow: the facts wrap whole, nothing of them is cut away, and the row's third line has its time.
    let narrow = card(&screen(&mut s, 60, 30), "#30");
    let said = narrow[1..3].iter().map(|l| l.trim()).collect::<Vec<_>>().join(" · ");
    assert_eq!(said, facts, "{narrow:?}");
    assert!(narrow.iter().all(|l| sw::text::width(l) <= 60), "{narrow:?}");
    assert!(narrow.last().unwrap().ends_with("1m") && narrow.len() == 6, "{narrow:?}");
    // Long names: the facts take more lines, and none is cut or left out, the update time least of all.
    let long = with("Teach the parser", json!({ "id": "a-project-with-a-long-name/30", "state": "working", "stage": "working", "msg": "Writing the tests", "steps": [{ "at": step, "msg": "Parser passes" }], "onIt": { "role": "agent", "program": "claude", "model": "claude-opus-with-a-long-model-name" } }));
    let mut s = board(&w, vec![long]); s.sel = "a-project-with-a-long-name/30".into(); relist(&mut s);
    for cols in [60, 46] {
        let l = screen(&mut s, cols, 40);
        let at = l.iter().position(|x| x.contains("Teach the parser")).unwrap();
        let facts: String = l[at + 1..].iter().take_while(|x| !x.contains("Writing the tests")).map(|x| x.trim_start_matches(['▌', ' ']).trim_matches('│').trim()).collect::<Vec<_>>().join(" ");
        for part in ["a-project-with-a-long-name", "working", "agent claude", "claude-opus-with-a-long-model-name", &format!("updated {}", when(step)), "(a step it reported)"] { assert!(facts.contains(part), "{part} at {cols}: {facts}"); }
    }
    sw::clock::set(None);
}

#[test]
fn what_is_not_known_is_said_so_and_a_reviewer_is_never_given_the_workers_model() {
    use sw::shown::session::on_it;
    let base = || obj(json!({ "id": "p/1", "agent": "claude", "state": "working", "stage": "working", "model": "opus", "link": { "pane": "w1:p1" } }));
    assert_eq!(on_it(&base(), || panic!("a worker reads no reviewer setting")), json!({ "role": "agent", "program": "claude", "model": "opus" }));
    // The agent that took over, before its own run said its model: the model of its setting.
    let mut over = base(); over.put("on", "codex/gpt-6.1"); over.del("model");
    assert_eq!(on_it(&over, String::new), json!({ "role": "agent", "program": "codex", "model": "gpt-6.1" }));
    // Under review: the reviewer's program and model, from the one that took over, else its setting; never "opus".
    let mut rev = base(); rev.put("stage", "reviewing"); rev.put("link", json!({ "pane": "w1:p1", "reviewer": { "pane": "w1:p2", "kind": "codex" } }));
    assert_eq!(on_it(&rev, || "codex".into()), json!({ "role": "reviewer", "program": "codex", "model": "" }));
    rev.put("reviewerOn", "codex/gpt-6.1");
    assert_eq!(on_it(&rev, || panic!("the one that took over is known")), json!({ "role": "reviewer", "program": "codex", "model": "gpt-6.1" }));
    // While it plans: the plan's writer.
    let mut plan = base(); plan.put("stage", "plan"); plan.put("plan", json!({ "home": "/x", "writer": { "kind": "claude", "model": "fable" } }));
    assert!(sw::plan::planner(&plan));
    assert_eq!(on_it(&plan, String::new), json!({ "role": "planner", "program": "claude", "model": "fable" }));
    // On a card: an unknown model and no recorded fact are said so; a task with no agent has no one.
    let w = world();
    sw::clock::set(Some(NOW));
    let mut s = board(&w, vec![with("Old row", json!({ "id": "proj/31", "state": "working", "stage": "working", "msg": "Busy", "onIt": { "role": "agent", "program": "claude", "model": "" } })),
        with("Review row", json!({ "id": "proj/32", "state": "working", "stage": "reviewing", "msg": "Reading", "onIt": { "role": "reviewer", "program": "codex", "model": "" } }))]);
    let l = screen(&mut s, 160, 200);
    assert_eq!(card(&l, "#31")[1].trim(), "proj · working · agent claude · model unknown · no update recorded", "{l:?}");
    assert!(card(&l, "#32")[1].contains("reviewer codex · default model"), "{l:?}");
    assert!(card(&l, "#1")[1].trim() == "proj · to do · no update recorded", "{l:?}");
    sw::clock::set(None);
}

#[test]
fn the_update_time_is_the_latest_fact_recorded_a_question_by_when_it_was_asked() {
    use sw::board::view::fields::updated;
    let asked = NOW - 2 * MIN;
    let q = with("Asks", json!({ "id": "p/1", "state": "blocked", "stage": "asks", "kind": "question", "stageSince": NOW - 9 * MIN, "blocked": { "at": asked, "kind": "question", "msg": "Which?" } }));
    assert_eq!(updated(&q), Some((asked, "its question")));
    // At work with nothing from the Watcher: its stage and its run starting, whichever is later.
    let wk = with("Works", json!({ "id": "p/2", "state": "working", "stage": "working", "stageSince": NOW - 9 * MIN, "since": NOW - 4 * MIN }));
    assert_eq!(updated(&wk), Some((NOW - 4 * MIN, "its run starting")));
    // What was seen of its run counts only for the role at work now; a hand-over is a fact too.
    let mut seen = wk.clone(); seen.put("watch", json!({ "role": "agent", "at": NOW - MIN, "msg": "Reading", "from": "transcript" }));
    assert_eq!(updated(&seen), Some((NOW - MIN, "its conversation")));
    seen.put("watch", json!({ "role": "reviewer", "at": NOW - MIN, "msg": "Reading" }));
    assert_eq!(updated(&seen), Some((NOW - 4 * MIN, "its run starting")));
    seen.put("handovers", json!([{ "at": NOW - 30000, "role": "agent", "from": "claude", "to": "codex", "why": "out of allowance" }]));
    assert_eq!(updated(&seen), Some((NOW - 30000, "a hand-over")));
    assert_eq!(updated(&with("Old", json!({ "id": "p/3", "state": "idle", "stage": "todo" }))), None);
}

#[test]
fn every_card_has_its_next_action_and_tasks_of_every_project_stand_in_one_column() {
    let w = world();
    sw::clock::set(Some(NOW));
    let far = with("Their parser", json!({ "id": "other/4", "state": "working", "stage": "working", "msg": "Elsewhere", "link": { "pane": "w9:p1" } }));
    let mut s = board(&w, vec![far]);
    let l = screen(&mut s, 200, 200);
    let tags: Vec<String> = s.items.iter().filter(|r| !r.b("archivedAt")).map(|r| sw::board::tags::row_tag(r, &s.data.keys)).collect();
    for tag in &tags { let c = card(&l, tag); assert!(c.iter().any(|x| x.trim_start().starts_with("next ")), "{tag} has no next action: {c:?}"); }
    let projects: std::collections::BTreeSet<String> = l.iter().filter_map(|x| x.trim_start().trim_start_matches('│').trim_start().split(" · ").next().filter(|p| ["proj", "other"].contains(p)).map(String::from)).collect();
    assert_eq!(projects.len(), 2, "both projects, one list: {}", l.join("\n"));
    sw::clock::set(None);
}

#[test]
fn cards_are_bounded_every_line_is_the_tasks_and_a_small_list_is_the_compact_one() {
    let w = world();
    sw::clock::set(Some(NOW));
    let mut s = board(&w, vec![]);
    for (cw, ch) in [(120, 40), (60, 30)] {
        let l = screen(&mut s, cw, ch);
        assert!(s.list_cards, "{cw}×{ch}");
        let (top, _) = s.list_at.unwrap();
        // Every line of a card is its task's: a click anywhere on it is a click on the task.
        let mut runs: Vec<(String, usize)> = vec![];
        for id in &s.list_ids { match runs.last_mut() { Some((last, n)) if last == id => *n += 1, _ => runs.push((id.clone(), 1)) } }
        let most = if cw < 80 { 6 } else { 5 } + 2; // and its box's top and bottom
        for (id, n) in runs.iter().filter(|(id, _)| id.starts_with("proj/")) { assert!(*n <= if *id == s.sel { most + 2 } else { most }, "{id}: {n} lines at {cw}:\n{}", l.join("\n")); }
        let (id, n) = runs.iter().find(|(id, _)| id.starts_with("proj/") && *id != s.sel).cloned().unwrap();
        let y = top + s.list_ids.iter().position(|x| *x == id).unwrap() + n - 1;
        update(&mut s, Event::Click { x: 5, y: y as u16 });
        assert_eq!(s.sel, id, "the card's last line selects it at {cw}");
        s.sel = "proj/5".into(); relist(&mut s);
        // What a long list hides is counted, as on the compact list.
        let note = l.iter().rev().find(|x| x.trim_start().starts_with('↓')).unwrap();
        let shown: std::collections::BTreeSet<&String> = s.list_ids.iter().filter(|x| x.starts_with("proj/")).collect();
        let below: usize = note.trim_start()[3..].split_whitespace().next().unwrap().parse().unwrap();
        let above: usize = note.split("↑ ").nth(1).map(|x| x.split_whitespace().next().unwrap().parse().unwrap()).unwrap_or(0);
        assert_eq!(below + above + shown.len(), s.items.iter().filter(|r| !r.b("archivedAt")).count(), "{note}");
    }
    // Too narrow or too low for cards: the compact list, and the cards again when there is room.
    screen(&mut s, 39, 30); assert!(!s.list_cards);
    screen(&mut s, 120, 11); assert!(!s.list_cards);
    screen(&mut s, 120, 40); assert!(s.list_cards);
    sw::clock::set(None);
}

#[test]
fn drawing_the_cards_asks_no_agent_and_no_helper_anything() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working", "screen": "● Editing\n" }] }));
    let id = w.add("Live one"); delegate(&id); settle(&id);
    let mut b = common::board::open_first(&w.root, 40);
    assert!(b.s.cards, "a first board shows the cards");
    let (calls_before, events_before) = (calls(&w), sw::journal::read().0.len());
    for cols in [200, 120, 80, 60, 40] { b.screen(cols); }
    assert_eq!(calls(&w), calls_before, "drawing asks herdr and the agents nothing");
    assert_eq!(sw::journal::read().0.len(), events_before, "and starts no helper");
    assert!(b.text().contains("agent claude"), "who is on it was read with the task: {}", b.text());
}
