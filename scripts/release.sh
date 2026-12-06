#!/bin/sh
# Makes a release in one run: `scripts/release.sh X.Y.Z [--yes]` bumps the version, writes the CHANGELOG entry from the
# titles of the PRs merged since the last tag, opens and merges the release/X.Y.Z PR, tags the merge commit and runs
# `herdr-cooker update`; docs/release.md. `--entry X.Y.Z` only prints the entry for `NUMBER<TAB>TITLE` lines on stdin
# (no git, no gh). It stops at the first error and goes on only after a yes (`--yes` is the yes).
set -eu

say() { echo "release: $*"; }
die() { echo "release: $*" >&2; exit 1; }
# Runs "$@" every 5 s, up to 60 times, until it prints something, and prints that; else stops with message $1.
wait_for() {
    what=$1; shift
    for _ in $(seq 60); do
        out=$("$@") && [ -n "$out" ] && { echo "$out"; return; }
        sleep 5
    done
    die "$what"
}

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
base=$(git rev-parse HEAD)
[ "$base" = "$(git rev-parse origin/main)" ] || die "main is not origin/main: pull or push first"
# Ask origin, not the local list: tags fetched from another remote must not count as releases.
origin_refs=$(git ls-remote --tags --refs origin 'v*') || die "cannot list the tags of origin"
origin_tags=$(echo "$origin_refs" | sed 's|.*refs/tags/||')
echo "$origin_tags" | grep -qFx "$tag" && die "the tag $tag exists already on origin"
current=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
[ "$current" != "$version" ] && [ "$(printf '%s\n' "$current" "$version" | sort -V | tail -n 1)" = "$version" ] ||
    die "$version is not above the current version $current"
if git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then
    say "the tag $tag is only in this clone, not on origin: 'git tag -d $tag' removes it"
    [ $yes = 1 ] || die "stopped; nothing was changed"
    git tag -d "$tag" >/dev/null
    say "removed the local tag $tag"
fi

# The last release is the nearest of origin's tags, never a local-only one (they become the --match patterns).
set --
for t in $origin_tags; do set -- "$@" --match "$t"; done
[ $# -gt 0 ] && last=$(git describe --tags --abbrev=0 "$@") || die "no earlier version tag"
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
DRAFT=$draft awk '{ print } /^# Changelog$/ && !done { print ""; print ENVIRON["DRAFT"]; done = 1 }' CHANGELOG.md > CHANGELOG.md.new
mv CHANGELOG.md.new CHANGELOG.md
for f in Cargo.toml herdr-plugin.toml; do grep -qx "version = \"$version\"" $f || die "$f was not bumped"; done
grep -q "\"version\": \"$version\"" package.json || die "package.json was not bumped"
grep -q "^## $version " CHANGELOG.md || die "CHANGELOG.md has no '# Changelog' line to put the entry under"

say "opening the PR"
git commit -qam "release: $version"
git push -q -u origin "$branch"
gh pr create --base main --head "$branch" --title "release: $version" --body "$draft"
say "waiting for CI"
# Right after the PR is opened GitHub may not list its checks yet, and `gh pr checks` would fail with "no checks reported".
wait_for "no CI check started on $branch" \
    gh pr view "$branch" --json statusCheckRollup --jq '.statusCheckRollup | length | select(. > 0)' >/dev/null
gh pr checks "$branch" --watch --fail-fast
# A PR merged into main meanwhile would be in this release but in no CHANGELOG entry.
git fetch -q origin main
[ "$(git rev-parse origin/main)" = "$base" ] ||
    die "main moved while CI ran: close the PR, delete $branch here and on origin, switch to main and run again"
gh pr merge "$branch" --merge --delete-branch

say "tagging the merge commit"
git switch -q main
git pull -q --ff-only origin main
merge=$(gh pr view "$branch" --json mergeCommit --jq .mergeCommit.oid)
[ "$(git rev-parse HEAD)" = "$merge" ] || die "main is not at the merge commit $merge: tag it by hand"
[ "$(git rev-parse "$merge^1")" = "$base" ] ||
    die "main moved just before the merge: add its new PRs to the $version entry of CHANGELOG.md, then tag by hand"
git tag "$tag" "$merge"
git push -q origin "$tag"

say "waiting for the Release workflow of $tag"
id=$(wait_for "the Release workflow did not start for $tag" \
    gh run list --workflow release.yml --branch "$tag" --json databaseId --jq '.[0].databaseId // empty')
gh run watch "$id" --exit-status
# An install still on herdr-board 1.x has the program by its old name: it updates itself onto this one all the same.
hb=$(command -v herdr-cooker || command -v herdr-board || echo "${HERDR_COOKER_HOME:-$HOME/.herdr-cooker}/data/bin/herdr-cooker")
[ -x "$hb" ] || die "herdr-cooker is neither on PATH nor at $hb: run 'herdr-cooker update $version' by hand"
say "updating"
"$hb" update "$version"
say "done: $version"
