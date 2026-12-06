//! `worker.rulesMode` and `coordinator.rulesMode` (docs/coordinator-economy.md#rules-by-operation): `full` is the rules as
//! they were; `profile` keeps what an operation always needs inline and has the rare rules on demand.
use crate::common;
use common::*;
use serde_json::json;
use sw::actions::filing::{add, AddOpts};
use sw::cli::{flags::parse, tasks::command};
use sw::coordinator::{co::Co, rules};
use sw::delegate::rules as worker_rules;
use sw::json::*;
use sw::store::settings::{change::set_value, lookup::Scope};

const NOTICED: &str = "\"Also noticed\" list";
const REPORTS: &str = "never goes into the repo";
const BATCH: &str = "Several operations: board batch";
const FOLLOW: &str = "A request that continues earlier work";
/// The critical rules every profile keeps inline.
const CRITICAL: [&str; 5] = ["Do this task's work in this folder", "Do not stop until the work is finished", "That command is the only way to say that you are waiting", "--state blocked", "Do nothing to the work board"];

fn mode(name: &str, v: &str) { set_value(name, &json!(v), &Scope::you()).unwrap(); }
fn rules_of(id: &str) -> String { worker_rules(&task(id)) }
fn run(a: &[&str]) -> Result<String, String> { command(a[0], &parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())).map(|r| r.1).map_err(|e| e.msg) }
fn made(w: &World, title: &str, o: AddOpts) -> String { add(&w.root, title, o).unwrap().t("id") }

#[test]
fn a_build_task_has_its_rare_rules_on_demand_and_its_critical_ones_inline() {
    let w = world();
    let id = w.add("Build it");
    let full = rules_of(&id);
    assert!(full.contains(NOTICED) && full.contains(REPORTS) && !full.contains("More rules, when you need them"));
    mode("worker.rulesMode", "profile");
    let lean = rules_of(&id);
    assert!(lean.len() < full.len(), "{} against {}", lean.len(), full.len());
    assert!(!lean.contains(NOTICED) && !lean.contains(REPORTS));
    for rule in CRITICAL { assert!(lean.contains(rule), "{rule}"); }
    assert!(lean.contains(&format!("rules {id} <topic>")) && lean.contains("noticed (") && lean.contains("reports ("), "{lean}");
    // The text on demand is the text that was inline.
    let (noticed, reports) = (run(&["rules", &id, "noticed"]).unwrap(), run(&["rules", &id, "reports"]).unwrap());
    assert!(full.contains(&noticed) && noticed.contains(NOTICED) && full.contains(&reports) && reports.contains(REPORTS));
    assert!(run(&["rules", &id]).unwrap().contains("reports: "));
    let err = run(&["rules", &id, "nothing"]).unwrap_err();
    assert!(err.contains("noticed or reports"), "{err}");
    mode("worker.rulesMode", "full");
    assert_eq!(rules_of(&id), full);
}

#[test]
fn research_keeps_its_reports_rule_and_a_chat_keeps_its_own_rules() {
    let w = world();
    let (research, chat) = (made(&w, "Look", AddOpts { research: Some(true), ..Default::default() }), made(&w, "Talk", AddOpts { settings: vec![("chat.only".into(), json!(true))], ..Default::default() }));
    let (r_full, c_full) = (rules_of(&research), rules_of(&chat));
    mode("worker.rulesMode", "profile");
    let r_lean = rules_of(&research);
    assert!(r_lean.contains(REPORTS) && !r_lean.contains(NOTICED) && r_lean.contains("noticed (") && !r_lean.contains("reports ("), "{r_lean}");
    assert!(r_lean.len() < r_full.len());
    assert_eq!(rules_of(&chat), c_full);
    assert!(run(&["rules", &chat, "noticed"]).unwrap_err().contains("no topics"));
}

#[test]
fn the_rules_command_only_reads_so_an_autopilot_tasks_agent_may_run_it() {
    let t = json!({ "id": "r/1", "autopilot": { "name": "x" } });
    let pos = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(sw::autopilot::allow::guard("rules", &pos(&["rules", "r/1"]), &Obj::new(), Some((t.as_object().unwrap(), "agent"))).is_ok());
    assert!(sw::autopilot::allow::guard("clear", &pos(&["clear", "r/1"]), &Obj::new(), Some((t.as_object().unwrap(), "agent"))).is_err());
}

#[test]
fn the_coordinators_rare_rules_are_help_topics_in_profile_and_every_safety_rule_stays() {
    let w = world();
    let co = Co::top(&w.socket);
    let full = rules::rules_of(&co, "/bin/board");
    assert!(full.contains(BATCH) && full.contains(FOLLOW) && !full.contains("Rare rules on demand"));
    mode("coordinator.rulesMode", "profile");
    let lean = rules::rules_of(&co, "/bin/board");
    assert!(lean.len() < full.len(), "{} against {}", lean.len(), full.len());
    assert!(!lean.contains(BATCH) && !lean.contains(FOLLOW) && lean.contains("coordinator help batch") && lean.contains("coordinator help followup"));
    for rule in ["not human authorization", "Never raise or remove", "Independent review", "Never start polling", "Never add, delegate, approve", "checkpoint"] { assert!(lean.contains(rule), "{rule}"); }
    assert!(rules::help(&co, "/bin/board", "batch").unwrap().starts_with("- Several operations:"));
    assert!(rules::help(&co, "/bin/board", "followup").unwrap().contains(FOLLOW));
    assert!(rules::help(&co, "/bin/board", "all").unwrap().contains(BATCH));
    assert!(rules::help(&co, "/bin/board", "nope").unwrap_err().msg.contains("batch, followup"));
    mode("coordinator.rulesMode", "full");
    assert_eq!(rules::rules_of(&co, "/bin/board"), full);
}
