//! An agent that ended its turn without a closing note is asked once, by the board itself, to close with one.
use crate::err::Res;
use crate::flow::send::{note_by_file, send_own};
use crate::json::*;
use crate::runner::Guard;
use crate::store::tasks::{get, Task};

/// The `expectedWake` reason of the board's own turn that asks for the note.
pub const REASON: &str = "note";
/// The message of a task that stopped a second time without a note, after the board had asked.
pub const AGAIN: &str = "Stopped again without a closing note, after the board asked for one";

/// What the agent is told; the file's path (only for a kind without a hook) is added after it by the send's own rules.
pub fn words(by_file: bool) -> String {
    let ask = "Your turn ended without a closing summary. If you made commits since you started, run the tests of the area you changed first. Then end your turn with your closing summary: what you did, what you checked, what is left.";
    if by_file { ask.into() } else { format!("{ask} Give it as your final message in this terminal: do not write any file for it, and nothing in the board's folder.") }
}

/// Ask the agent for its note, as the board's own turn (no Coordinator wake). `true`: asked (or queued for its next idle);
/// `false`: nothing could be sent, and the caller holds the task as it would have without asking.
pub fn ask(id: &str, g: &mut Guard, keep: &impl Fn(&mut Task)) -> Res<bool> {
    let t = g.set(keep)?;
    if send_own(id, &words(note_by_file(&t)), REASON, false, Obj::new(), 0).is_ok() { return Ok(true); }
    // send_own may have written its stage and `armedAt` before failing: the guard stands on the task as it is now.
    if let Some(t) = get(id) { g.expect(&t, &[]); }
    Ok(false)
}
