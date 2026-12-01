//! Going into a task's active session (flow/talk.rs: talker): its reviewer's pane while it is under review (also a
//! review comparing attempts, whose parent has no agent pane of its own), else its agent's, reopened as jobs.rs reopens it. A reviewer is never started from here: one whose pane is gone, or
//! now holds another terminal, is said so. The board, the web board and another machine's board all go through this.
use super::jobs::reopen;
use crate::err::Res;
use crate::flow;
use crate::flow::pane_owner::{reviewers_pane, runs_another};
use crate::flow::talk::talker;
use crate::json::*;
use crate::store::tasks::{find, Task};

/// The active session's pane, whether an agent runs in it, and the task as it is now. `restart`: an exited agent's
/// program is started again in its conversation (jobs.rs: reopen); a reviewer's never is.
pub fn reopen_session(id: &str, restart: bool) -> Res<(Value, bool, Task)> {
    let t = find(id)?;
    if talker(&t) != "reviewer" { return reopen(id, restart); }
    flow::live::assert_here(&t)?;
    let api = flow::task::h(&t);
    let pane = api.pane_get(t.at("link").at("reviewer").s("pane")).filter(|p| reviewers_pane(&t, p.s("terminal_id")));
    let gone = || format!("Its reviewer's terminal is gone. The review goes on by itself, or {} reviews it again.", crate::board::keys::key_name("sendBack"));
    let Some(pane) = pane else { crate::fail!("{}", gone()) };
    let agent = api.agent_get(pane.s("pane_id"))?;
    if runs_another(&t, "reviewer", &pane, agent.as_ref()) { crate::fail!("{}", gone()) }
    Ok((pane, agent.is_some(), t))
}
