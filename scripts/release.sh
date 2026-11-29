#!/bin/sh
# Makes a release in one run: `scripts/release.sh X.Y.Z [--yes]` bumps the version, writes the CHANGELOG entry from the
# titles of the PRs merged since the last tag, opens and merges the release/X.Y.Z PR, tags the merge commit and runs
# `herdr-board update`; docs/release.md. `--entry X.Y.Z` only prints the entry for `NUMBER<TAB>TITLE` lines on stdin
# (no git, no gh). It stops at the first error and goes on only after a yes (`--yes` is the yes).
set -eu

say() { echo "release: $*"; }
die() { echo "release: $*" >&2; exit 1; }

# The CHANGELOG entry of version $1 for the `NUMBER<TAB>TITLE` lines on stdin: by PR number, each ending in one dot after its number.
entry() {
    echo "## $1 (${RELEASE_DATE:-$(date +%F)})"
    echo
    sort -n | awk -F'\t' '{ sub(/\.$/, "", $2); printf "- %s (#%s).\n", $2, $1 }'
}

yes=0 only_entry=0 version=
for a in "$@"; do
    case $a in
        --yes) yes=1 ;;
        --entry) only_entry=1 ;;
        *) version=$a ;;
    esac
done
printf '%s' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || die "usage: scripts/release.sh X.Y.Z [--yes] (got '$version')"
[ $only_entry = 1 ] && { entry "$version"; exit 0; }

for c in git gh cargo; do command -v $c >/dev/null || die "$c is not installed"; done
cd "$(dirname "$0")/.."
tag=v$version branch=release/$version
[ "$(git branch --show-current)" = main ] || die "not on main: switch to a clean main first"
[ -z "$(git status --porcelain)" ] || die "the working tree is not clean"
git fetch -q origin main --tags
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || die "main is not origin/main: pull or push first"
git rev-parse -q --verify "refs/tags/$tag" >/dev/null && die "the tag $tag exists already"
grep -qx "version = \"$version\"" Cargo.toml && die "Cargo.toml is at $version already"

last=$(git describe --tags --abbrev=0 --match 'v*') || die "no earlier version tag"
since=$(git log -1 --format=%cI "$last")
say "PRs merged since $last ($since)"
prs=$(gh pr list --state merged --base main --limit 500 --search "merged:>$since" --json number,title,headRefName \
    --jq '.[] | select(.headRefName | startswith("release/") | not) | "\(.number)\t\(.title)"')
draft=$(echo "$prs" | entry "$version")
[ -n "$prs" ] || die "no PR was merged since $last"
echo "$draft"
if [ $yes = 0 ]; then
    printf 'Go on? [y/N] ' >&2
    read -r ok </dev/tty
    case $ok in y | Y | yes) ;; *) die "stopped; nothing was changed" ;; esac
fi

say "bumping to $version on $branch"
git switch -q -c "$branch"
sed -i "s/^version = \".*\"$/version = \"$version\"/" Cargo.toml herdr-plugin.toml
sed -i "0,/\"version\": \".*\"/s//\"version\": \"$version\"/" package.json
cargo update --workspace --offline
{ sed -n 1,2p CHANGELOG.md; echo "$draft"; echo; sed -n '3,$p' CHANGELOG.md; } > CHANGELOG.md.new && mv CHANGELOG.md.new CHANGELOG.md
grep -qx "version = \"$version\"" Cargo.toml || die "Cargo.toml was not bumped"
grep -qx "version = \"$version\"" herdr-plugin.toml || die "herdr-plugin.toml was not bumped"
grep -q "\"version\": \"$version\"" package.json || die "package.json was not bumped"

say "opening the PR"
git commit -qam "release: $version"
git push -q -u origin "$branch"
gh pr create --base main --head "$branch" --title "release: $version" --body "$draft"
say "waiting for CI"
gh pr checks "$branch" --watch --fail-fast
gh pr merge "$branch" --merge --delete-branch

say "tagging the merge commit"
git switch -q main
git pull -q --ff-only origin main
merge=$(gh pr view "$branch" --json mergeCommit --jq .mergeCommit.oid)
[ "$(git rev-parse HEAD)" = "$merge" ] || die "main is not at the merge commit $merge: tag it by hand"
git tag "$tag" "$merge"
git push -q origin "$tag"

say "waiting for the Release workflow of $tag"
id=
for _ in $(seq 60); do
    id=$(gh run list --workflow release.yml --branch "$tag" --json databaseId --jq '.[0].databaseId // empty')
    [ -n "$id" ] && break
    sleep 5
done
[ -n "$id" ] || die "the Release workflow did not start for $tag"
gh run watch "$id" --exit-status
hb=$(command -v herdr-board || echo "${HERDR_BOARD_HOME:-$HOME/.herdr-board}/data/bin/herdr-board")
[ -x "$hb" ] || die "herdr-board is neither on PATH nor at $hb: run 'herdr-board update $version' by hand"
say "updating"
"$hb" update "$version"
say "done: $version"
