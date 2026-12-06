//! What still answers to herdr-board, the name before herdr-cooker: the context block an older version attached to a
//! Coordinator's message, hidden from the chat like this version's; the Coordinator's rules block it wrote, replaced
//! where it is and never written twice; another machine that has the program only by the old name. The home folder,
//! the plugin and the variables: take_over_board.rs.
use sw::coordinator::context::{bare, CLOSE, OPEN};
use sw::coordinator::rules::write_rules;

#[test]
fn an_older_versions_context_block_is_hidden_from_the_chat_like_this_ones() {
    assert_eq!(bare(&format!("continue this{OPEN}{{}}{CLOSE}")), "continue this");
    assert_eq!(bare("continue this\n\n<herdr-board-context>\n{\"requestId\":1}\n</herdr-board-context>"), "continue this");
    assert_eq!(bare("only words"), "only words");
}

#[test]
fn the_rules_block_an_older_version_wrote_is_replaced_where_it_is_and_never_written_twice() {
    let dir = std::env::temp_dir().join(format!("old-names-rules-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let old = "# Mine\n\n<!-- herdr-board: the Coordinator's standing rules. The board writes what is between this line and the closing one, at every start: your own notes go outside them. -->\nold rules\n<!-- /herdr-board -->\nA note below.\n";
    std::fs::write(dir.as_path().join("AGENTS.md"), old).unwrap();
    write_rules(dir.as_path(), "amp", "new rules").unwrap();
    let now = std::fs::read_to_string(dir.as_path().join("AGENTS.md")).unwrap();
    assert!(now.starts_with("# Mine\n\n<!-- herdr-cooker: ") && now.ends_with("new rules\n<!-- /herdr-cooker -->\nA note below.\n"), "{now}");
    assert!(!now.contains("herdr-board") && !now.contains("old rules"), "{now}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_machine_that_has_the_program_only_by_its_old_name_is_asked_again_by_that_name() {
    let w = crate::common::world_with(crate::common::Opts::default());
    let far = crate::far::Far::new(&w.base);
    let m = sw::remote::Machine { target: "me@vm-old".into(), label: "vm-old".into(), ..Default::default() };
    far.old_name("vm-old");
    far.answers("vm-old", "hello", &serde_json::json!({ "ok": true, "version": "1.7.0" }));
    assert_eq!(sw::remote::ask(&m, "hello", None, 5000).unwrap()["version"], "1.7.0");
    // A machine that has neither: why it did not answer is the new name's, not the old one's.
    let m = sw::remote::Machine { target: "me@vm-none".into(), label: "vm-none".into(), ..Default::default() };
    far.ends("vm-none", "hello", "", "zsh: command not found: herdr-cooker\n", 127);
    let why = sw::remote::ask(&m, "hello", None, 5000).unwrap_err();
    assert_eq!(why["line"], "herdr-cooker is not found there", "{why}");
}
