//! A done task whose branch brings main nothing (its changes are there already under other hashes, as after a squash
//! merge) loses its worktree and its branch; a real difference, or an uncommitted file, keeps them.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use sw::json::*;
use sw::store::tasks::{update, Change};

/// A task done by a worker's commit, with that content brought into main as one other commit (a squash merge): its stage is
/// done and nothing has cleaned it up yet.
fn squashed(w: &World, n: i64) -> Obj {
    w.script(json!({ "worker": [{ "files": { format!("s{n}.txt"): "x\n" }, "commit": format!("s{n}"), "note": "Did it." }] }));
    let id = w.add(&format!("Squash {n}"));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    git(&w.root, &["merge", "--squash", t.s("branch")]);
    git(&w.root, &["commit", "-qm", &format!("squashed {n}")]);
    assert!(!git_ok(&w.root, &["merge-base", "--is-ancestor", t.s("branch"), "HEAD"]), "the hashes differ");
    update(&id, |c| { c.put("stage", "done"); Ok(Change::Write) }).unwrap();
    t
}
fn git_ok(dir: &Path, a: &[&str]) -> bool { sw::store::repos::git_ok(dir, a) }
fn branch_there(w: &World, t: &Obj) -> bool { git_ok(&w.root, &["rev-parse", "--verify", &format!("refs/heads/{}", t.s("branch"))]) }
fn kept(id: &str) -> String { task(id).arr("kept").first().map(text).unwrap_or_default() }

#[test]
fn a_squash_merged_branch_and_its_clean_worktree_are_removed() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = squashed(&w, 1);
    sw::land::cleanup_job(t.s("id"), "merged");
    let c = task(t.s("id"));
    assert!(c.b("cleaned") && !c.b("kept"), "{}", kept(t.s("id")));
    assert!(!Path::new(t.s("worktree")).exists()); assert!(!branch_there(&w, &t));
}

#[test]
fn main_moving_on_after_the_squash_changes_nothing() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = squashed(&w, 1);
    std::fs::write(w.root.join("later.txt"), "later\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "later"]);
    sw::land::cleanup_job(t.s("id"), "merged");
    assert!(task(t.s("id")).b("cleaned"), "{}", kept(t.s("id")));
    assert!(!Path::new(t.s("worktree")).exists()); assert!(!branch_there(&w, &t));
}

#[test]
fn a_real_difference_or_an_uncommitted_file_keeps_the_worktree_and_the_branch() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = squashed(&w, 1);
    let tree = Path::new(t.s("worktree"));
    std::fs::write(tree.join("new.txt"), "new\n").unwrap(); git(tree, &["add", "-A"]); git(tree, &["commit", "-qm", "new"]);
    sw::land::cleanup_job(t.s("id"), "merged");
    assert!(kept(t.s("id")).contains("unmerged work"), "{}", kept(t.s("id")));
    assert!(tree.exists() && branch_there(&w, &t));
    let u = squashed(&w, 2);
    let tree = Path::new(u.s("worktree"));
    std::fs::write(tree.join("loose.txt"), "loose\n").unwrap();
    sw::land::cleanup_job(u.s("id"), "merged");
    assert!(kept(u.s("id")).contains("uncommitted changes"), "{}", kept(u.s("id")));
    assert!(tree.exists() && branch_there(&w, &u));
}

#[test]
fn removing_a_squash_merged_task_deletes_its_branch() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = squashed(&w, 1);
    let (_, kept, _) = sw::actions::archive::clear(t.s("id")).unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    assert!(!Path::new(t.s("worktree")).exists()); assert!(!branch_there(&w, &t));
}

#[test]
fn the_sweep_removes_a_kept_worktree_once_main_has_its_work() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = squashed(&w, 1);
    let tree = Path::new(t.s("worktree"));
    std::fs::write(tree.join("new.txt"), "new\n").unwrap(); git(tree, &["add", "-A"]); git(tree, &["commit", "-qm", "new"]);
    sw::land::cleanup_job(t.s("id"), "merged");
    assert!(kept(t.s("id")).contains("unmerged work"), "{}", kept(t.s("id")));
    sw::leftovers::sweep::sweep(); settle(t.s("id"));
    assert!(tree.exists() && branch_there(&w, &t), "still unmerged: kept");
    git(&w.root, &["merge", "--squash", t.s("branch")]); git(&w.root, &["commit", "-qm", "squashed new"]);
    sw::leftovers::sweep::sweep();
    let c = settle(t.s("id"));
    assert!(c.b("cleaned") && !c.b("kept") && !c.s("msg").contains("Kept:"), "{}", c.s("msg"));
    assert!(!tree.exists() && !branch_there(&w, &t));
}
