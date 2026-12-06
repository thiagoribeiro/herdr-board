//! [real programs] `scripts/release.sh`: the CHANGELOG entry it builds from a list of PRs (no git, no gh), and the
//! runs it refuses before any call to gh (a bad version, a branch other than main, a version below the current one), its
//! handling of tags (origin's, local-only) and the last release it finds.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn script() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/release.sh") }

fn run(script: &Path, args: &[&str], dir: &Path, path: &str, stdin: &str) -> Output {
    let mut c = Command::new("sh").arg(script).args(args).current_dir(dir)
        .env("PATH", path).env("RELEASE_DATE", "2026-12-01").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    c.wait_with_output().unwrap()
}

#[test]
fn real_programs_the_changelog_entry_lists_the_prs_by_number_with_the_date() {
    let o = run(&script(), &["--entry", "1.6.0"], Path::new("/"), &std::env::var("PATH").unwrap(), "21\tBe fast.\n5\tAsk first?\n9\tPlain title\n");
    assert!(o.status.success());
    assert_eq!(String::from_utf8_lossy(&o.stdout), "## 1.6.0 (2026-12-01)\n\n- Ask first? (#5).\n- Plain title (#9).\n- Be fast (#21).\n");
}

#[test]
fn real_programs_a_bad_version_another_branch_or_a_lower_version_is_refused_before_gh() {
    let base = std::env::temp_dir().join(format!("sw-release-script-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("bin")).unwrap();
    // A gh that proves it was never reached: it exits 9.
    let gh = base.join("bin/gh");
    std::fs::write(&gh, "#!/bin/sh\nexit 9\n").unwrap();
    std::fs::set_permissions(&gh, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", base.join("bin").display(), std::env::var("PATH").unwrap());

    let bad = run(&script(), &["1.6"], &base, &path, "");
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("usage: scripts/release.sh X.Y.Z"));

    // The script finds the repo from its own folder, so give it a copy in a repo that is on another branch.
    let repo = base.join("repo");
    std::fs::create_dir_all(repo.join("scripts")).unwrap();
    std::fs::copy(script(), repo.join("scripts/release.sh")).unwrap();
    let git = |a: &[&str]| assert!(Command::new("git").args(a).current_dir(&repo).output().unwrap().status.success(), "git {a:?}");
    git(&["init", "-q", "-b", "work"]);
    let o = run(&repo.join("scripts/release.sh"), &["1.6.0"], &repo, &path, "");
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("not on main"));

    // On a clean main equal to its origin, at 1.5.0: a lower version is refused.
    std::fs::write(repo.join("Cargo.toml"), "[workspace.package]\nversion = \"1.5.0\"\n").unwrap();
    let origin = base.join("origin.git");
    git(&["switch", "-q", "-c", "main"]);
    git(&["add", "."]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "start"]);
    git(&["clone", "-q", "--bare", ".", origin.to_str().unwrap()]);
    git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&["tag", "v1.4.5"]);
    let o = run(&repo.join("scripts/release.sh"), &["1.4.5", "--yes"], &repo, &path, "");
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("1.4.5 is not above the current version 1.5.0"), "{o:?}");
    git(&["tag", "-d", "v1.4.5"]); // still there: a refused run deletes nothing

    // A tag only in this clone is not a release: it is reported, and only --yes removes it.
    let stderr = |o: &Output| String::from_utf8_lossy(&o.stderr).into_owned();
    let tags = || String::from_utf8_lossy(&Command::new("git").args(["tag"]).current_dir(&repo).output().unwrap().stdout).into_owned();
    git(&["tag", "v1.6.0"]);
    let o = run(&repo.join("scripts/release.sh"), &["1.6.0"], &repo, &path, "");
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("only in this clone, not on origin: 'git tag -d v1.6.0'"), "{o:?}");
    assert_eq!(tags(), "v1.6.0\n");
    let o = run(&repo.join("scripts/release.sh"), &["1.6.0", "--yes"], &repo, &path, "");
    assert!(String::from_utf8_lossy(&o.stdout).contains("removed the local tag v1.6.0"), "{o:?}");
    assert_eq!(tags(), "");
    // The last release is the nearest tag origin has, not a newer local-only one.
    git(&["tag", "v1.5.0"]);
    git(&["push", "-q", "origin", "v1.5.0"]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "next"]);
    git(&["push", "-q", "origin", "main"]);
    git(&["tag", "v1.5.5"]);
    let o = run(&repo.join("scripts/release.sh"), &["1.6.0", "--yes"], &repo, &path, "");
    assert!(String::from_utf8_lossy(&o.stdout).contains("PRs merged since v1.5.0 "), "{o:?}");
    // A tag that origin has stops it for good.
    git(&["tag", "v1.6.0"]);
    git(&["push", "-q", "origin", "v1.6.0"]);
    let o = run(&repo.join("scripts/release.sh"), &["1.6.0", "--yes"], &repo, &path, "");
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("the tag v1.6.0 exists already on origin"), "{o:?}");
    let _ = std::fs::remove_dir_all(&base);
}
