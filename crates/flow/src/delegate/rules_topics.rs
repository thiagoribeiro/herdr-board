//! The rare rules of a task's agent as topics (`worker.rulesMode`, docs/coordinator-economy.md#rules-by-operation): with
//! `profile` they are not in its rules, one line says that `rules <id> <topic>` prints them; with `full` they are in
//! the rules as ever. A topic is one `Topic` variant: its name, its hint and its text are written once, here, for both.
//! No model chooses anything.
use crate::err::Res;
use crate::json::*;
use crate::{chat_only as c, research as r};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Topic { Noticed, Reports }
const ALL: [Topic; 2] = [Topic::Noticed, Topic::Reports];
impl Topic {
    fn name(self) -> &'static str { match self { Topic::Noticed => "noticed", Topic::Reports => "reports" } }
    /// When it is wanted: the line in the rules says it.
    fn why(self) -> &'static str { match self { Topic::Noticed => "what to do with unrelated work you come across", Topic::Reports => "where a report, a review or a research result goes" } }
    fn text(self, t: &Obj) -> String {
        match self {
            Topic::Noticed => format!("If you come across unrelated work that should be done (a bug elsewhere, a follow-up), do not do it and do not add it as a task: mention it in a short \"Also noticed\" list at the end of your closing note{}, one line each with the file it is in, and carry on. Nothing else is done with it. There is no command for suggesting a task any more: where this task's description asks for \"suggestions on this task\", that list is what it gets.", if r::is_research(t) { " (your result)" } else { " (and of your report, if you write one)" }),
            Topic::Reports => r::report_rule(t),
        }
    }
    /// Left out of the rules of this task under `profile`: a conversation has the short rules of its own, and a research
    /// task writes reports, so it keeps that topic inline.
    fn apart(self, t: &Obj) -> bool { !c::is_chat(t) && (self != Topic::Reports || !r::is_research(t)) }
    /// Its line in the rules: its text, unless `moved` says it is on demand.
    pub fn inline(self, t: &Obj, moved: &[Topic]) -> String { if moved.contains(&self) { String::new() } else { self.text(t) } }
}
/// The topics moved out of this task's rules (`w`: its work settings): none with `full`.
pub fn moved(t: &Obj, w: &Obj) -> Vec<Topic> {
    if w.s("worker.rulesMode") != "profile" { return vec![]; }
    ALL.into_iter().filter(|k| k.apart(t)).collect()
}
/// The line that says where the rest is: empty when nothing was moved.
pub fn pointer(t: &Obj, moved: &[Topic]) -> String {
    if moved.is_empty() { return String::new(); }
    let list = moved.iter().map(|k| format!("{} ({})", k.name(), k.why())).collect::<Vec<_>>().join("; ");
    format!("More rules, when you need them: {} rules {} <topic>, with a topic of: {list}.", crate::flow::send::shim().display(), t.s("id"))
}
/// What `rules <id> <topic>` prints; without a topic, the topics there are.
pub fn text(t: &Obj, topic: &str) -> Res<String> {
    if c::is_chat(t) { crate::fail!("A conversation keeps all its rules in its own: it has no topics"); }
    if topic.is_empty() { return Ok(ALL.iter().map(|k| format!("{}: {}", k.name(), k.why())).collect::<Vec<_>>().join("\n")); }
    match ALL.iter().find(|k| k.name() == topic) {
        Some(k) => Ok(k.text(t)),
        None => crate::fail!("No rules topic \"{topic}\". Use {}", ALL.map(Topic::name).join(" or ")),
    }
}
