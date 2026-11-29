# Making a release

`scripts/release.sh X.Y.Z` does the whole release in one run, with `git`, `gh` and `cargo` only (no LLM, nothing to
guess): the same steps that used to be done by hand. Run it from a clean `main`.

```sh
scripts/release.sh 1.6.0          # shows the CHANGELOG draft and asks before it changes anything
scripts/release.sh 1.6.0 --yes    # the same, without the question
scripts/release.sh --entry 1.6.0  # only prints the entry for "NUMBER<TAB>TITLE" lines on stdin (no git, no gh)
```

## What it does

1. Refuses to start unless the version is `X.Y.Z`, you are on `main`, the working tree is clean, `main` is
   `origin/main`, the tag `vX.Y.Z` does not exist and `Cargo.toml` is not at that version yet.
2. Lists the PRs merged into `main` since the last `v*` tag (the `release/…` PRs left out) and builds the entry
   `## X.Y.Z (date)` with one line per PR, in PR number order: `- Title (#N).` It shows it and asks `Go on? [y/N]`.
   Nothing has been changed until your yes. To change its words, answer no, rename the PR titles on GitHub and run it
   again.
3. On the branch `release/X.Y.Z`: sets the version in `Cargo.toml`, `herdr-plugin.toml` and `package.json`, lets
   `cargo update --workspace --offline` write it into `Cargo.lock`, and puts the entry at the top of `CHANGELOG.md`.
4. Commits `release: X.Y.Z`, pushes the branch and opens the PR, with the entry as its body.
5. Waits for the PR's checks (`gh pr checks --watch --fail-fast`), then merges it with a merge commit.
6. Tags the merge commit `vX.Y.Z` and pushes the tag: `.github/workflows/release.yml` builds and publishes the files.
7. Waits for that workflow, then runs `herdr-board update X.Y.Z`.

Every step prints a `release: …` line, and the script stops at the first error: you see where it stopped.

## When it stops halfway

There is no resume. Finish by hand from where it stopped:

- **The checks failed:** fix it on `release/X.Y.Z`, push, then merge the PR, tag and update as below.
- **Tag:** `git switch main && git pull --ff-only && git tag vX.Y.Z && git push origin vX.Y.Z`. The workflow fails
  when the tag is not the version in `Cargo.toml` and `herdr-plugin.toml`.
- **Update:** once the Release run is green, `herdr-board update X.Y.Z`.
