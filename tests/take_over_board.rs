//! herdr-board 1.x taken over by herdr-cooker: its home folder moved with a link left, the paths in its files and its
//! launcher made the new ones, its how-to and herdr's blocks made this version's; its key's action and its plugin only
//! once herdr runs the new plugin; a home folder of its own left where it is; the old 0.2 projects in the same folder
//! never carried; a run cut off finished by the next. And the old name's variables and paths read as the new ones.
use crate::common::{world_with, Opts};
use crate::takeover_kit::*;
use sw::json::*;
use sw::store::files::read_obj;
use sw::store::old_installs::board;

#[test]
fn herdr_boards_home_moves_into_herdr_cookers_with_its_paths_launcher_and_extras_made_this_versions() {
    let w = world_with(Opts::default());
    let m = machine(&w.base);
    m.board_1x();
    let (b, to) = (m.at(".herdr-board"), m.at(".herdr-cooker"));
    let (old, new) = (b.display().to_string(), to.display().to_string());
    let before = all(&b);
    assert!(sw::take_over::due(&m.p));
    let f = Fake { old_running: true, ..Default::default() };
    let r = m.run(&f);
    // The folder moved whole; the old name is a link to it, so a path still held reaches every file.
    assert!(is_link(&b) && std::fs::canonicalize(&b).unwrap() == to && !is_link(&to));
    assert_eq!(all(&b).keys().collect::<Vec<_>>(), all(&to).keys().collect::<Vec<_>>());
    // The paths the board reads back are the new ones; another folder's that only starts the same stays.
    assert_eq!(read(&to.join("data/tasks/hb/3/task.json")), format!(r#"{{"id":"hb/3","repo":"hb","note":"{new}/data/tasks/hb/3/closing-note.md","report":"~/.herdr-cooker/reports/hb/3/","other":"{old}-legacy/x"}}"#));
    assert!(read(&to.join("data/tasks/hb/3/hook-agent.json")).contains(&format!("'{new}/data/bin/herdr-cooker' turn-ended")));
    for f in ["data/tasks/hb/3/artifacts/check.txt", "data/coordinator/default/chat/notes.md", "reports/hb/3/report.md", "models.toml"] { assert_eq!(read(&to.join(f)), before[f], "{f}"); }
    // The launcher agents were handed by the old name runs this version; a link beside the old one on the PATH.
    assert_eq!(read(&to.join("data/bin/herdr-board")), LAUNCHER);
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(to.join("data/bin/herdr-board")).unwrap().permissions().mode() & 0o111, 0o111, "still a program");
    assert_eq!(std::fs::read_link(m.at(".local/bin/herdr-cooker")).unwrap(), to.join("data/bin/herdr-cooker"));
    assert!(is_link(&m.at(".local/bin/herdr-board")));
    // Its processes: stopped, and this version's started last.
    assert_eq!(*f.calls.borrow(), vec![format!("stop herdr-board {new}/data"), "config".into(), "start keeper,page server".into()]);
    // Its how-to folders are gone, and from the record of what the plugin wrote; another path there stays.
    for d in [".claude/skills", ".codex/skills"] { assert!(!exists(&m.at(d).join("herdr-board"))); }
    assert_eq!(strings(read_obj(&to.join("data/extras.json")).unwrap().at("skillPaths")), vec![m.at("elsewhere/mine").display().to_string()]);
    // herdr's config: its blocks are this version's with the same key, but its actions keep the old id until herdr runs
    // the new plugin: the key must open a plugin herdr has.
    let c = read(&m.p.herdr_config);
    assert!(!c.contains("# >>> herdr-board") && c.contains(&sw::extras::block_text("key", "prefix+a")) && c.contains(&sw::extras::block_text("sidebar", "")), "{c}");
    assert!(c.contains("command = \"herdr-board.coordinator\""), "{c}");
    let rec = read_obj(&to.join("moved.json")).unwrap();
    assert_eq!(rec.at("data").s("to"), format!("{old}/data")); // its earlier move stays as it was
    assert_eq!((rec.at("board").s("from"), rec.at("board").s("to"), rec.at("board").s("state")), (old.as_str(), new.as_str(), "done"));
    assert_eq!((rec.at("takeOver").s("board"), rec.at("takeOver").s("boardPlugin")), ("done", "due"));
    assert!(r.said[0].starts_with("herdr-board is herdr-cooker now: everything in ~/.herdr-board"), "{:?}", r.said);
    assert!(r.said[1].contains("its keeper and page server restarted on this version, its how-to replaced"), "{:?}", r.said);
    // A run that is not the new plugin's finds nothing more to do, and changes nothing.
    let (home, config) = (all(&m.home), read(&m.p.herdr_config));
    assert!(!sw::take_over::due(&m.p));
    let again = m.run(&Fake::default());
    assert!(again.said.is_empty());
    assert_eq!((all(&m.home), read(&m.p.herdr_config)), (home, config));
    // A look says how to finish, while herdr has only the old plugin.
    let d = m.doctor(&Fake::default());
    assert!(d.iter().any(|l| l.starts_with("herdr-board: moved into ~/.herdr-cooker on ") && l.contains("~/.herdr-board is a link to it")), "{d:?}");
    assert!(d.iter().any(|l| l.contains("install it as herdr-cooker")), "{d:?}");
}

#[test]
fn once_herdr_runs_the_new_plugin_the_keys_action_follows_and_the_old_plugin_is_switched_off_once() {
    let w = world_with(Opts::default());
    let m = machine(&w.base);
    m.board_1x();
    m.run(&Fake::default());
    let n = m.as_new_plugin();
    let f = Fake { plugin_on: std::cell::RefCell::new(true), ..Default::default() };
    let r = n.run(&f);
    let c = read(&m.p.herdr_config);
    assert!(c.contains("command = \"herdr-cooker.coordinator\"") && c.contains("command = \"herdr-cooker.open\"") && !c.contains("herdr-board."), "{c}");
    assert!(r.said.iter().any(|l| l.starts_with("The herdr-board plugin is switched off in herdr")), "{:?}", r.said);
    assert_eq!(read_obj(&m.at(".herdr-cooker/moved.json")).unwrap().at("takeOver").s("boardPlugin"), "done");
    let config = read(&m.p.herdr_config);
    let again = n.run(&Fake::default());
    assert!(again.said.is_empty() && read(&m.p.herdr_config) == config);
    // herdr not switching the old plugin off (its server down) leaves the key and the step as they were, to be tried again.
    let m4 = machine(&w.base);
    m4.board_1x();
    m4.run(&Fake::default());
    let n4 = m4.as_new_plugin();
    let before = read(&m4.p.herdr_config);
    let r = n4.run(&Fake { off_fails: true, ..Default::default() });
    assert!(r.left.iter().any(|l| l.contains("could not be switched off")) && read(&m4.p.herdr_config) == before, "{:?}", r.left);
    assert_eq!(read_obj(&m4.at(".herdr-cooker/moved.json")).unwrap().at("takeOver").s("boardPlugin"), "due");
    // herdr refusing the change leaves the plugin's part due, to be done by a later run.
    let m3 = machine(&w.base);
    m3.board_1x();
    m3.run(&Fake::default());
    let n3 = m3.as_new_plugin();
    let r = n3.run(&Fake { reject: true, ..Default::default() });
    assert!(r.left.iter().any(|l| l.contains("herdr-board's key and sidebar rows")), "{:?}", r.left);
    assert_eq!(read_obj(&m3.at(".herdr-cooker/moved.json")).unwrap().at("takeOver").s("boardPlugin"), "due");
    n3.run(&Fake::default());
    assert!(read(&m3.p.herdr_config).contains("command = \"herdr-cooker.open\""));
    let again = n.run(&Fake::default());
    assert!(again.said.is_empty() && read(&m.p.herdr_config) == config);
    // A look (doctor) that finds the new plugin installed does the same, when no run of it has yet.
    let m2 = machine(&w.base);
    m2.board_1x();
    m2.run(&Fake::default());
    m2.doctor(&Fake { new_installed: true, ..Default::default() });
    assert!(read(&m2.p.herdr_config).contains("command = \"herdr-cooker.open\""));
}

#[test]
fn a_home_folder_named_elsewhere_stays_and_the_old_projects_in_herdr_boards_folder_are_never_carried() {
    let w = world_with(Opts::default());
    // HERDR_COOKER_HOME names a home folder of its own: ~/.herdr-board is not taken into it.
    let m = machine(&w.base);
    m.board_1x();
    let mut env = m.env.clone();
    env.insert("HERDR_COOKER_HOME".into(), m.at("elsewhere/home").display().to_string());
    let p = sw::store::old_installs::places(&m.home, &env);
    assert!(!board::due(&p));
    // The old 0.2's projects beside herdr-board 1.x's files: set aside first, the rest moved.
    let m = machine(&w.base);
    m.board_1x();
    m.old_rust_beside();
    let r = m.run(&Fake::default());
    let legacy = m.at(".herdr-board-legacy");
    assert!(legacy.join("gtm-ai/PROJECT.md").exists() && !m.at(".herdr-cooker/gtm-ai").exists(), "{:?}", r);
    assert!(m.at(".herdr-cooker/data/tasks/hb/3/task.json").exists() && is_link(&m.at(".herdr-board")));
}

#[test]
fn a_run_cut_off_after_herdr_boards_move_is_finished_by_the_next_one() {
    let w = world_with(Opts::default());
    let m = machine(&w.base);
    m.board_1x();
    let took = board::take_home(&m.p, &sw::store::move_home::swap_now);
    assert_eq!(took.how.as_deref(), Some("moved"));
    assert_eq!(read_obj(&m.at(".herdr-cooker/moved.json")).unwrap().at("takeOver").s("board"), "due");
    assert!(sw::take_over::due(&m.p));
    let r = m.run(&Fake::default());
    assert!(r.said.iter().any(|l| l.starts_with("herdr-board: ")), "{:?}", r.said);
    assert_eq!(read(&m.at(".herdr-cooker/data/bin/herdr-board")), LAUNCHER);
    assert!(!sw::take_over::due(&m.p));
}

#[test]
fn the_old_names_variables_and_paths_into_the_old_home_folder_are_read_as_the_new_ones() {
    use sw::brand::moved_path;
    assert_eq!(moved_path("/h/.herdr-board", "/h"), "/h/.herdr-cooker");
    assert_eq!(moved_path("/h/.herdr-board/data", "/h/"), "/h/.herdr-cooker/data");
    assert_eq!(moved_path("/h/.herdr-board-legacy", "/h"), "/h/.herdr-board-legacy");
    assert_eq!(moved_path("/elsewhere/board", "/h"), "/elsewhere/board");
    assert_eq!(moved_path("1", ""), "1");
    // The plugin's id: herdr names it to the plugin's own commands; the tests never ask a real herdr.
    assert_eq!(sw::brand::plugin_id(), "herdr-cooker");
    assert!(sw::brand::is_our_program("herdr-board-linux-x86_64") && sw::brand::is_our_program("herdr-cooker") && !sw::brand::is_our_program("bash"));
}
