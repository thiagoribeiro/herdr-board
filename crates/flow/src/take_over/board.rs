//! herdr-board 1.x taken over beyond its home folder (store/old_installs/board.rs moves that): the launcher agents were
//! handed by the old name kept and made this version's, its keeper and page server restarted on this version, the
//! paths in the board's own files made the new ones, its how-to replaced by this version's, its marked blocks in herdr's
//! config made this version's; and once herdr runs this plugin (herdr-cooker), its key's action named by the new id
//! and the old plugin switched off. docs/old-installs.md has the story.
use super::{herdr_config, outside, Report, Sys};
use crate::brand::{NAME, OLD_NAME};
use crate::json::*;
use crate::store::move_home::{short, Env};
use crate::store::old_installs::{board, Places};

/// What this step left for the end of the take-over: the processes to start again on this version.
#[derive(Default)]
pub struct Done { pub restart: Option<Vec<String>>, pub config: bool }

/// The files' part, once after the move (`board` due) or again on a look (`force`, once it moved).
pub fn files(p: &Places, env: &Env, sys: &dyn Sys, t: &mut Obj, text: &mut String, r: &mut Report, force: bool, moved: bool) -> Done {
    let mut out = Done::default();
    if !(t.s("board") == "due" || (force && moved)) { return out; }
    let data = p.to.join("data");
    // Agents and hooks started before hold the old launcher's path: it stays, running this version.
    let old_launcher = data.join("bin").join(OLD_NAME);
    super::keep_launcher(&old_launcher, sys);
    let linked = path_link(p, env);
    let stopped = sys.stop_old(&data, OLD_NAME);
    let fixed = board::fix_paths(p);
    let skills = outside::undo_skill(p, &outside::skill_dirs(p, env), OLD_NAME);
    let (next, changed) = herdr_config::take_board_blocks(text);
    *text = next; out.config = changed;
    out.restart = Some(stopped.clone());
    let mut done = vec![];
    if !stopped.is_empty() { done.push(format!("its {} restarted on this version", stopped.join(" and "))); }
    if !skills.is_empty() { done.push("its how-to replaced by this version's".into()); }
    if let Some(l) = linked { done.push(format!("{} made beside its link on your PATH", short(&l, &p.home))); }
    if fixed > 0 && t.s("board") == "due" { done.push(format!("the paths in {fixed} of the board's files made the new ones")); }
    if t.s("board") == "due" {
        r.said.push(format!("herdr-board is {NAME} now: everything in {} (tasks, settings, reports, the Coordinator's chat) is in {}, and {} is a link to it, so whatever still runs carries on.", short(&p.board, &p.home), short(&p.to, &p.home), short(&p.board, &p.home)));
        t.put("board", "done");
    }
    if !done.is_empty() { r.said.push(format!("herdr-board: {}.", done.join(", "))); }
    out
}
/// A link `herdr-board` on the PATH (in ~/.local/bin, or XDG_BIN_HOME) to the old launcher gets a `herdr-cooker`
/// beside it, to the new one: typing either name runs this version. Returns the link made.
fn path_link(p: &Places, env: &Env) -> Option<std::path::PathBuf> {
    let dir = env.get("XDG_BIN_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| p.home.join(".local/bin"));
    let (old, new) = (dir.join(OLD_NAME), dir.join(NAME));
    let to = std::fs::read_link(&old).ok()?;
    let launchers = [p.board.join("data/bin").join(OLD_NAME), p.to.join("data/bin").join(OLD_NAME)];
    if !launchers.contains(&to) || std::fs::symlink_metadata(&new).is_ok() { return None; }
    std::os::unix::fs::symlink(p.to.join("data/bin").join(NAME), &new).ok().map(|_| new)
}
/// The plugin's part: only once herdr runs this plugin as herdr-cooker (this run is its, or a look finds it
/// installed), since the key's action and the plugin that answers it must change together. Until then the old plugin
/// runs this version, by its own id (brand.rs). None: not now; Some(whether herdr's config changed). The caller marks it
/// done once herdr's config holds the change (take_over.rs), so a change herdr refused is tried again.
pub fn plugin(env: &Env, sys: &dyn Sys, t: &mut Obj, text: &mut String, r: &mut Report, force: bool) -> Option<bool> {
    if t.s("boardPlugin") != "due" { return None; }
    let here = env.get("HERDR_PLUGIN_ID").map(|v| v == NAME).unwrap_or(false);
    if !here && !(force && sys.new_plugin_installed()) {
        if force { r.left.push(format!("herdr still runs this version as the herdr-board plugin: install it as {NAME} (herdr plugin install {}), and the old one is switched off by itself.", crate::install::REPO)); }
        return None;
    }
    // Both plugins on would both answer herdr's events: the step stays due until the old one is off.
    match sys.old_plugin_off(OLD_NAME) {
        Some(true) => r.said.push(format!("The herdr-board plugin is switched off in herdr: {NAME} is the one that runs now. Remove it when you like: herdr plugin uninstall {OLD_NAME}.")),
        Some(false) => {}
        None => { r.left.push(format!("The old herdr-board plugin could not be switched off now (is herdr running?): it is tried again, or run: herdr plugin disable {OLD_NAME}")); return None; }
    }
    let (next, changed) = herdr_config::take_board_actions(text);
    *text = next;
    Some(changed)
}
/// A look at every start: is the plugin's part waiting for this very run (herdr runs this as herdr-cooker)?
pub fn plugin_due_here(t: &Value) -> bool { t.s("boardPlugin") == "due" && std::env::var("HERDR_PLUGIN_ID").as_deref() == Ok(NAME) }
