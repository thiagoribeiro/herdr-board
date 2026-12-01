//! Whose agent runs in a herdr pane: herdr hands a closed pane's id to the next pane opened in its space, so a task's
//! saved pane id names its agent (or its reviewer) only while the terminal in that pane is one it was seen in. A done
//! task's old pane id given to a coordinator is the coordinator's, not the task's, and so is a pane a coordinator runs
//! in now, in the terminal saved with it, whatever a task has on record.
use super::live::{owns_pane, terminals};
use crate::herdr::Herdr;
use crate::json::*;
use crate::leftovers::sweep::ended;
use crate::store::tasks::Task;

/// The terminal in a pane now, "" when herdr cannot say.
pub fn terminal_of(socket: &str, pane: &str) -> String {
    if pane.is_empty() { return String::new(); }
    Herdr::new(Some(socket.into())).pane_get(pane).map(|p| p.t("terminal_id")).unwrap_or_default()
}
/// Is the pane with terminal `term` ("" when herdr cannot say) still the task's agent's? A terminal it was never seen
/// in is another's. Once its agent has ended (done, archived), only a terminal it was seen in counts: nothing looks
/// after an ended task's link, so its pane id has most likely gone to someone else.
pub fn agents_pane(t: &Task, term: &str) -> bool {
    if !ended(t) { return owns_pane(t, &json!({ "terminal_id": term })); }
    !term.is_empty() && terminals(t).iter().any(|k| k == term)
}
/// The same for its reviewer: the terminal saved with the reviewer's link. A link saved without one (an older version)
/// counts while the task has not ended.
pub fn reviewers_pane(t: &Task, term: &str) -> bool {
    let r = t.at("link").at("reviewer");
    if !term.is_empty() && r.b("terminal") { return r.s("terminal") == term; }
    !ended(t)
}
/// Does someone else's agent run in pane `p` than the task's `role`'s ("agent" or "reviewer")? `agent`: what herdr says
/// runs there (None: nothing). By the name the role's agent was started with (`link.agent`, `link.reviewer.agent`);
/// on a link saved without one, by the terminals it was seen in. herdr hands a closed pane's id, and a space's root, to
/// the next pane opened there: whatever runs in it is never put in front, nor saved, as the task's.
pub fn runs_another(t: &Task, role: &str, p: &Value, agent: Option<&Value>) -> bool {
    let Some(a) = agent else { return false };
    let link = if role == "reviewer" { t.at("link").at("reviewer") } else { t.at("link") };
    if link.b("agent") { return a.s("name") != link.s("agent"); }
    !if role == "reviewer" { reviewers_pane(t, p.s("terminal_id")) } else { agents_pane(t, p.s("terminal_id")) }
}
/// Is pane `pane`, with terminal `term`, a coordinator's now: its saved pane, in the terminal saved with it? herdr never
/// hands a terminal id out again, so no task's agent runs there, whatever pane and terminal a task has on record.
pub fn coordinators_pane(socket: &str, pane: &str, term: &str) -> bool {
    if pane.is_empty() || term.is_empty() { return false; }
    crate::coordinator::state::all(socket).into_iter().any(|co| crate::coordinator::state::get(&co).map(|c| c.s("pane") == pane && c.s("terminal") == term).unwrap_or(false))
}
/// The task among `tasks` whose agent or reviewer runs in pane `pane` of herdr session `socket` now, and as which.
/// herdr is asked for the pane's terminal once, and only when a task names the pane. A coordinator's pane is no task's.
pub fn whose(tasks: impl IntoIterator<Item = Task>, socket: &str, pane: &str) -> Option<(Task, &'static str)> {
    if pane.is_empty() { return None; }
    let mut term: Option<String> = None;
    let mut now = || term.get_or_insert_with(|| terminal_of(socket, pane)).clone();
    let found = tasks.into_iter().find_map(|t| {
        let l = t.at("link");
        if !crate::herdr::cli::same_socket(l.s("socket"), socket) { return None; }
        if l.s("pane") == pane && agents_pane(&t, &now()) { return Some((t, "agent")); }
        if l.at("reviewer").s("pane") == pane && reviewers_pane(&t, &now()) { return Some((t, "reviewer")); }
        None
    })?;
    (!coordinators_pane(socket, pane, &now())).then_some(found)
}
