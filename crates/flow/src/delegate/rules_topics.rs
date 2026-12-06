//! The rare rules of a task's agent as topics (`worker.rulesMode`, docs/coordinator-economy.md#rules-by-operation): with
//! `profile` they are not in its rules, one line says that `rules <id> <topic>` prints them; with `full` they are in
//! the rules as ever. The text of a topic is written once, here, for both. No model chooses anything.
use crate::err::Res;
use crate::json::*;
use crate::{chat_only as c, research as r};

/// Each topic and when it is wanted: the line in the rules says it.
const TOPICS: [(&str, &str); 2] = [
    ("noticed", "what to do with unrelated work you come across"),
    ("reports", "where a report, a review or a research result goes"),
];
/// The topics moved out of this task's rules, for its operation: none with `full`. A conversation has the short rule of
/// its own, and a research task writes reports, so they keep theirs inline.
pub fn moved(t: &Obj, w: &Obj) -> Vec<&'static str> {
    if w.s("worker.rulesMode") != "profile" || c::is_chat(t) { return vec![]; }
    TOPICS.iter().map(|(n, _)| *n).filter(|n| *n != "reports" || !r::is_research(t)).collect()
}
/// The line that says where the rest is: empty when nothing was moved.
pub fn pointer(t: &Obj, moved: &[&str]) -> String {
    if moved.is_empty() { return String::new(); }
    let list = TOPICS.iter().filter(|(n, _)| moved.contains(n)).map(|(n, why)| format!("{n} ({why})")).collect::<Vec<_>>().join("; ");
    format!("More rules, when you need them: {} rules {} <topic>, with a topic of: {list}.", crate::flow::send::shim().display(), t.s("id"))
}
/// The "Also noticed" rule of a task that is not a conversation.
pub fn noticed(t: &Obj) -> String {
    format!("If you come across unrelated work that should be done (a bug elsewhere, a follow-up), do not do it and do not add it as a task: mention it in a short \"Also noticed\" list at the end of your closing note{}, one line each with the file it is in, and carry on. Nothing else is done with it. There is no command for suggesting a task any more: where this task's description asks for \"suggestions on this task\", that list is what it gets.", if r::is_research(t) { " (your result)" } else { " (and of your report, if you write one)" })
}
/// What `rules <id> <topic>` prints; without a topic, the topics there are.
pub fn text(t: &Obj, topic: &str) -> Res<String> {
    if c::is_chat(t) { crate::fail!("A conversation keeps all its rules in its own: it has no topics"); }
    match topic {
        "noticed" => Ok(noticed(t)),
        "reports" => Ok(r::report_rule(t)),
        "" => Ok(TOPICS.iter().map(|(n, why)| format!("{n}: {why}")).collect::<Vec<_>>().join("\n")),
        _ => crate::fail!("No rules topic \"{topic}\". Use {}", TOPICS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(" or ")),
    }
}
