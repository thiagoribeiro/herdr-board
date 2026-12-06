//! herdr-board 1.x's home folder, taken over: ~/.herdr-board (its data, settings, reports, the Coordinator's chat, the
//! models catalog) becomes ~/.herdr-cooker in the three whole steps of the one-time move (move_home.rs: no moment
//! without either path, a cut-off run finished by the next), and ~/.herdr-board is left a link to it, so an agent, a
//! hook or a launcher that still holds an old path carries on. The old 0.2's projects are set aside out of it first
//! (legacy.rs): they are never carried. Only the default place moves: a home folder named by HERDR_COOKER_HOME (or
//! the old HERDR_BOARD_HOME) somewhere else is left where it is. The paths written inside the board's own files are
//! made the new ones afterwards (superwork.rs's `fix_paths_from`), with the rest of the take-over (flow/take_over/board.rs).
use super::legacy::old_entries;
use super::superwork::Took;
use super::{Places, BOARD_ID};
use crate::json::*;
use crate::store::files::{read_obj, write_json};
use crate::store::move_home::{lstat, move_one, real, Part};
use std::path::Path;

/// The default place of this version's home folder: only that one takes herdr-board's in.
fn default_to(p: &Places) -> bool { p.to == p.home.join(crate::store::files::HOME_NAME) }
/// herdr-board's folder is there to take over: a real folder (not the link this move leaves) with nothing of the old
/// 0.2 left in it, and this version's home folder is in its default place.
pub fn due(p: &Places) -> bool {
    default_to(p) && lstat(&p.board).map(|m| m.is_dir()).unwrap_or(false) && real(&p.board) != real(&p.to)
}
/// The move (old_installs.rs: `take_files` holds the lock, and has set the old projects aside). `busy`: not done now:
/// this run works on the folder where it is.
pub fn take_home(p: &Places, swap: &dyn Fn(&Path, &Path) -> bool) -> Took {
    if !due(p) { return Took::default(); }
    if !old_entries(&p.board).is_empty() { return Took { busy: true, ..Default::default() }; } // never carried with them
    // Its record of its own earlier moves (moved.json) is in that folder: this move is one more entry in it, "board".
    let part = Part { what: "board", from: p.board.clone(), to: p.to.clone(), key: "HERDR_COOKER_HOME" };
    let file = p.board.join("moved.json");
    let mut rec = read_obj(&file).unwrap_or_default();
    let how = move_one(&part, &mut rec, &file, &p.board.join("set-aside"), swap).ok().flatten();
    if how.is_none() && due(p) { return Took { busy: true, ..Default::default() }; }
    if how.is_some() {
        let file = super::superwork::record_file(p);
        let mut rec = read_obj(&file).unwrap_or_default();
        let mut t = rec.o("takeOver").cloned().unwrap_or_default();
        t.put("board", "due");
        t.put("boardPlugin", "due");
        rec.put("takeOver", Value::Object(t));
        let _ = write_json(&file, &Value::Object(rec));
    }
    Took { how, ..Default::default() }
}
/// The paths into ~/.herdr-board written in the board's own files, made the same paths into ~/.herdr-cooker; the
/// launcher agents were handed, the new one. Returns how many files changed.
pub fn fix_paths(p: &Places) -> usize { super::superwork::fix_paths_from(p, &p.board, BOARD_ID) }
