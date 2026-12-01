//! Going into a task's active session (flow/pane_owner.rs: active_role): its reviewer's pane while it is under review,
//! else its agent's, reopened as jobs.rs reopens it. A reviewer is never started from here: one whose pane is gone, or
//! now holds another terminal, is said so. The board, the web board and another machine's board all go through this.
use super::jobs::reopen;
use crate::err::Res;
use crate::flow;
use crate::flow::pane_owner::{active_role, reviewers_pane};
use crate::json::*;
use crate::store::tasks::{find, Task};

/// The active session's pane, whether an agent runs in it, and the task as it is now. `restart`: an exited agent's
/// program is started again in its conversation (jobs.rs: reopen); a reviewer's never is.
pub fn reopen_session(id: &str, restart: bool) -> Res<(Value, bool, Task)> {
    let t = find(id)?;
    if active_role(&t) != "reviewer" { return reopen(id, restart); }
    flow::live::assert_live(&t)?;
    let api = flow::task::h(&t);
    let pane = api.pane_get(t.at("link").at("reviewer").s("pane")).filter(|p| reviewers_pane(&t, p.s("terminal_id")));
    let Some(pane) = pane else { crate::fail!("Its reviewer's terminal is gone. The review goes on by itself, or {} reviews it again.", crate::board::keys::key_name("sendBack")) };
    let has_agent = api.agent_get(pane.s("pane_id"))?.is_some();
    Ok((pane, has_agent, t))
}
