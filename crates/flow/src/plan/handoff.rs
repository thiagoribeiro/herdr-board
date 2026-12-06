//! The planner's structured handoff (`worker.handoff compact`, docs/coordinator-economy.md#handoff): beside `plan.md` the
//! planner saves `handoff.json`; the board only checks its shape and prints it, no model is called. A handoff that is
//! missing, invalid or older than the plan is none: the task goes the original way (the planner's conversation forked,
//! or the plan alone), as is one that prints longer than MAX. The requirements are the planner's own words.
use super::{plan_file, plan_folder};
use crate::json::*;
use crate::store::settings::lookup::setting_text;
use crate::store::tasks::Task;

/// The most characters a handoff may print: a longer one is none (the planner's conversation or the plan hold the rest).
const MAX: usize = 16000;
/// `worker.handoff`, read now.
pub fn compact(t: &Task) -> bool { setting_text("worker.handoff", Some(t)) == "compact" }
fn file(t: &Obj) -> std::path::PathBuf { plan_folder(t).join("handoff.json") }
/// What the planner is asked for, as the last sentence of its rule.
pub fn rule(t: &Obj) -> String {
    format!("Last of all, after the plan, save a handoff for the agent that builds as JSON in {} (it needs only `requirements`; leave out what you have none of): {{\"requirements\": [{{\"id\": \"R1\", \"text\": \"<what the task asks, in its own words>\", \"accept\": \"<how it is checked>\"}}], \"decisions\": [{{\"text\": \"\", \"why\": \"\"}}], \"constraints\": [\"\"], \"rejected\": [{{\"what\": \"\", \"why\": \"\"}}], \"refs\": [{{\"path\": \"\", \"symbol\": \"\", \"sha\": \"\"}}], \"steps\": [\"\"], \"open\": [\"\"], \"sources\": [\"\"]}}. Write the plan again and this again after it, when the plan is sent back.", file(t).display())
}
/// The handoff when it is valid, not older than the plan and not longer than MAX printed: `requirements` a non-empty list of `id` and `text`.
pub fn read(t: &Obj) -> Option<Value> {
    let when = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if when(&file(t))? < when(&plan_file(t))? { return None; }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file(t)).ok()?).ok()?;
    let ok = v.arr("requirements").iter().all(|r| r.at("id").is_string() && r.at("text").is_string());
    (!v.arr("requirements").is_empty() && ok && words(&v).chars().count() <= MAX).then_some(v)
}
/// What `t` is handed: the handoff of the plan's task `of`, when `t` is `compact` and it is valid.
pub fn given(t: &Task, of: &Obj) -> Option<Value> { if compact(t) { read(of) } else { None } }
/// A line per entry: the entry's text, or the listed fields of an object.
fn lines(v: &Value, name: &str, keys: &[&str]) -> Vec<String> {
    v.arr(name).iter().map(|x| match x.as_str() { Some(s) => s.to_string(), None => keys.iter().map(|k| x.t(k)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" — ") }).filter(|s| !s.is_empty()).map(|s| format!("- {s}")).collect()
}
/// The requirements alone: what the reviewer checks the work against.
pub fn requirements(v: &Value) -> String {
    v.arr("requirements").iter().map(|r| format!("- {}: {}{}", r.s("id"), r.s("text"), if r.b("accept") { format!(" (accepted when: {})", r.s("accept")) } else { String::new() })).collect::<Vec<_>>().join("\n")
}
/// The whole handoff, for the agent that builds.
pub fn words(v: &Value) -> String {
    const PARTS: [(&str, &str, &[&str]); 7] = [("Decisions, and why", "decisions", &["text", "why"]), ("Constraints", "constraints", &[]), ("Approaches rejected", "rejected", &["what", "why"]),
        ("Where to look", "refs", &["path", "symbol", "sha"]), ("Steps", "steps", &[]), ("Still open", "open", &[]), ("Sources", "sources", &[])];
    let mut out = vec![format!("What the planner hands over (the planner's own words):\nRequirements:\n{}", requirements(v))];
    out.extend(PARTS.iter().map(|(title, name, keys)| (title, lines(v, name, keys))).filter(|(_, l)| !l.is_empty()).map(|(title, l)| format!("{title}:\n{}", l.join("\n"))));
    out.join("\n")
}
