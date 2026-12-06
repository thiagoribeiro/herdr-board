//! The program's name, and the one it had before (herdr-board, up to 1.x): what still answers to the old name while
//! installs move over (docs/old-installs.md). The old environment variables are read as the new ones
//! (`mirror_old_env`), and the plugin's id in herdr is the one this copy actually runs as (`plugin_id`).
use std::sync::OnceLock;

/// The program, the plugin's id in herdr, and the name of the how-to and the launcher.
pub const NAME: &str = "herdr-cooker";
/// What it was called up to 1.x: the plugin's id, the program, the home folder `~/.herdr-board`.
pub const OLD_NAME: &str = "herdr-board";
/// The prefix of every variable of ours, and the one before.
pub const ENV_PREFIX: &str = "HERDR_COOKER_";
pub const OLD_ENV_PREFIX: &str = "HERDR_BOARD_";
/// Read only by the old herdr-board 0.2: never carried over.
const NOT_CARRIED: &[&str] = &["HERDR_BOARD_ROOT"];

/// The old name's variables, read as the new ones: each `HERDR_BOARD_X` this process got without a `HERDR_COOKER_X`
/// is set under the new name too. An agent, hook or script started by an older version still hands its variables on
/// by the old names (its launcher, `export HERDR_BOARD_HOME='~/.herdr-board'`, among them): a path into the old home
/// folder is the same path into the new one, where the first run moved it (store/old_installs/board.rs). Called first
/// thing in `main`, before any thread starts.
pub fn mirror_old_env() {
    let home = std::env::var("HOME").unwrap_or_default();
    let olds: Vec<(String, String)> = std::env::vars().filter(|(k, _)| k.starts_with(OLD_ENV_PREFIX) && !NOT_CARRIED.contains(&k.as_str())).collect();
    for (k, v) in olds {
        let new = format!("{ENV_PREFIX}{}", &k[OLD_ENV_PREFIX.len()..]);
        if std::env::var_os(&new).is_none() { unsafe { std::env::set_var(new, moved_path(&v, &home)) }; }
    }
}
/// A path into the old home folder (`<home>/.herdr-board`, or below it), made the same path into the new one; any other
/// value as it is.
pub fn moved_path(v: &str, home: &str) -> String {
    if home.is_empty() { return v.into(); }
    let old = format!("{}/.{OLD_NAME}", home.trim_end_matches('/'));
    match v.strip_prefix(&old) { Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{}/.{NAME}{rest}", home.trim_end_matches('/')), _ => v.into() }
}

/// The plugin's id in herdr that this copy runs as: herdr names it to the plugin's own commands (HERDR_PLUGIN_ID);
/// elsewhere (a shell), the one herdr has installed: this name, else the old one while only that is there.
pub fn plugin_id() -> String {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        match std::env::var("HERDR_PLUGIN_ID") { Ok(id) if id == NAME || id == OLD_NAME => return id, _ => {} }
        // The tests (and a fake herdr) never ask: a fake herdr answers only in the test's own thread.
        if crate::util::env_set(crate::store::never_real::TESTING) || crate::util::env_set("HERDR_COOKER_INLINE") || crate::herdr::cli::fake().is_some() { return NAME.into(); }
        installed_ids().map(|ids| if !ids.iter().any(|i| i == NAME) && ids.iter().any(|i| i == OLD_NAME) { OLD_NAME.into() } else { NAME.into() }).unwrap_or_else(|| NAME.into())
    }).clone()
}
/// The ids of the plugins herdr has installed, or None when it does not say.
pub fn installed_ids() -> Option<Vec<String>> {
    let out = crate::herdr::cli::run_raw(None, &crate::herdr::cli::args(&["plugin", "list", "--json"]), 8000, "").ok()?;
    let j: serde_json::Value = serde_json::from_str(&out).ok()?;
    let list = if j["result"]["plugins"].is_array() { &j["result"]["plugins"] } else { &j["plugins"] };
    Some(list.as_array()?.iter().filter_map(|p| p["plugin_id"].as_str().map(String::from)).collect())
}
/// The name `version` answers with: the old one when this file goes by it (`herdr-board-linux-x86_64`, as herdr-board
/// 1.x's `update` downloads it), which only then takes the file as a program of its own.
pub fn said_name() -> &'static str {
    let me = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    if me.contains(OLD_NAME) { OLD_NAME } else { NAME }
}
/// A program file of ours, by either name (`herdr-cooker`, `herdr-board-linux-x86_64`, …).
pub fn is_our_program(file_name: &str) -> bool { file_name.starts_with(NAME) || file_name.starts_with(OLD_NAME) }
