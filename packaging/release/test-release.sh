#!/usr/bin/env bash
# Tests of `packaging/release/release.sh`, the logic of the release workflow
# (.github/workflows/release.yml): the tag and version check, the tagged commit, the is-on-main
# check, the release notes, the installer files and their checksums, what to do with a release that
# already exists, and the whole publish sequence against a fake `gh` that keeps its releases in a
# file. No network and no GitHub access: the remote is a local bare repository.
#   usage: packaging/release/test-release.sh
# Needs bash, git, jq and sha256sum or shasum (all on GitHub's ubuntu runners and on macOS).
set -u
here=$(cd "$(dirname "$0")" && pwd)
script="$here/release.sh"
work=$(mktemp -d "${TMPDIR:-/tmp}/release-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
failed=0
# Every run of the script uses a private temporary folder; the last check of the suite wants it empty.
suite_tmp="$work/tmp"
mkdir "$suite_tmp"
export TMPDIR="$suite_tmp"

# Throwaway repositories must not depend on the user's git set-up (signing, default branch).
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid

ok() { echo "ok: $1"; }
bad() { echo "FAIL: $1" >&2; failed=1; }

# expect <name> <wanted exit status> <command...>: runs it, keeps its output in $out.
expect() {
    local name=$1 want=$2 got
    shift 2
    out=$("$@" 2>"$work/stderr")
    got=$?
    if [ "$got" -ne "$want" ]; then
        bad "$name: wanted exit status $want, got $got ($(cat "$work/stderr"))"
        return 1
    fi
    ok "$name"
}

# has <name> <text> <needle>: the text contains the needle.
has() {
    case "$2" in *"$3"*) ok "$1" ;; *) bad "$1: missing '$3' in: $2" ;; esac
}
hasnt() {
    case "$2" in *"$3"*) bad "$1: unexpected '$3' in: $2" ;; *) ok "$1" ;; esac
}
same() {
    if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: wanted '$3', got '$2'"; fi
}

cargo_toml() { # cargo_toml <file> <version>
    cat >"$1" <<EOF
[workspace]
members = ["crates/*"]

[workspace.package]
version = "$2"
edition = "2021"

[workspace.dependencies]
serde = { version = "9.9.9" }
EOF
}

# ---------------------------------------------------------------- check-tag
toml="$work/Cargo.toml"
cargo_toml "$toml" 0.4.1
expect "check-tag: v0.4.1 matches version 0.4.1" 0 "$script" check-tag v0.4.1 "$toml" &&
    same "check-tag: outputs version and pre-release" "$out" "$(printf 'version=0.4.1\nprerelease=true')"

cargo_toml "$toml" 1.0.0
expect "check-tag: v1.0.0 matches" 0 "$script" check-tag v1.0.0 "$toml" &&
    same "check-tag: 1.0.0 is not a pre-release" "$out" "$(printf 'version=1.0.0\nprerelease=false')"

cargo_toml "$toml" 0.10.0
expect "check-tag: 0.10.0 is above 0.4.1 (numbers, not text)" 0 "$script" check-tag v0.10.0 "$toml"
cargo_toml "$toml" 0.5.0
expect "check-tag: 0.5.0 is allowed" 0 "$script" check-tag v0.5.0 "$toml"
cargo_toml "$toml" 2.3.4
expect "check-tag: 2.3.4 is allowed" 0 "$script" check-tag v2.3.4 "$toml" &&
    has "check-tag: 2.3.4 is a release" "$out" "prerelease=false"

cargo_toml "$toml" 0.4.2
expect "check-tag: tag v0.4.1 with version 0.4.2 fails" 1 "$script" check-tag v0.4.1 "$toml"
has "check-tag: the failure names both" "$(cat "$work/stderr")" "0.4.2"

# Nothing releases 0.4.0 or anything older.
cargo_toml "$toml" 0.4.0
expect "check-tag: 0.4.0 is refused" 1 "$script" check-tag v0.4.0 "$toml"
cargo_toml "$toml" 0.3.9
expect "check-tag: 0.3.9 is refused" 1 "$script" check-tag v0.3.9 "$toml"
cargo_toml "$toml" 0.0.0
expect "check-tag: 0.0.0 is refused" 1 "$script" check-tag v0.0.0 "$toml"

cargo_toml "$toml" 0.4.1
# shellcheck disable=SC2016 # single quotes on purpose: these tags must not be expanded
for t in 0.4.1 v0.4 v0.4.1.2 v0.4.1-rc1 V0.4.1 v01.4.1 v0.04.1 v0.4.01 "v0.4.1 " " v0.4.1" \
    'v0.4.1;true' 'v0.4.1$(id)' "$(printf 'v0.4.1\nv0.4.1')" "" refs/tags/v0.4.1; do
    expect "check-tag: '$t' is not a version tag" 1 "$script" check-tag "$t" "$toml"
done

printf '[package]\nname = "x"\nversion = "0.4.1"\n' >"$toml"
expect "check-tag: no [workspace.package] version fails" 1 "$script" check-tag v0.4.1 "$toml"
expect "check-tag: a missing Cargo.toml fails" 1 "$script" check-tag v0.4.1 "$work/none.toml"
expect "check-tag: no arguments fails" 2 "$script" check-tag

# ---------------------------------------------------------------- tag-commit, check-on-main
repo="$work/repo"
remote="$work/remote.git"
git init -q -b main "$repo"
git -C "$repo" commit -q --allow-empty -m A
a=$(git -C "$repo" rev-parse HEAD)
git -C "$repo" commit -q --allow-empty -m B
b=$(git -C "$repo" rev-parse HEAD)
git -C "$repo" checkout -q -b side "$a"
git -C "$repo" commit -q --allow-empty -m C
c=$(git -C "$repo" rev-parse HEAD)
git -C "$repo" checkout -q main
git -C "$repo" tag v0.4.1 "$a"                       # lightweight
git -C "$repo" tag -a -m "release 0.4.2" v0.4.2 "$b" # annotated: the tag object is not the commit
git -C "$repo" tag v0.4.3 "$c"
git -C "$repo" tag x/v0.4.4 "$b"
git clone -q --bare "$repo" "$remote"
git -C "$repo" remote add origin "$remote"
git -C "$repo" fetch -q origin

expect "tag-commit: a lightweight tag" 0 "$script" tag-commit v0.4.1 "$remote" &&
    same "tag-commit: the lightweight tag's commit" "$out" "$a"
expect "tag-commit: an annotated tag" 0 "$script" tag-commit v0.4.2 "$remote" &&
    same "tag-commit: the annotated tag is peeled to its commit" "$out" "$b"
expect "tag-commit: a tag the remote does not have fails" 1 "$script" tag-commit v9.9.9 "$remote"
expect "tag-commit: only the exact tag name counts" 1 "$script" tag-commit v0.4.4 "$remote"
expect "tag-commit: the expected commit" 0 "$script" tag-commit v0.4.2 "$remote" "$b"
expect "tag-commit: a tag moved away from the expected commit fails" 1 \
    "$script" tag-commit v0.4.2 "$remote" "$a"
expect "tag-commit: a bad tag name fails" 1 "$script" tag-commit 'v0.4.2;x' "$remote"

expect "check-on-main: a commit of main" 0 "$script" check-on-main "$a" origin/main "$repo"
expect "check-on-main: the tip of main" 0 "$script" check-on-main "$b" origin/main "$repo"
expect "check-on-main: a commit of another branch fails" 1 "$script" check-on-main "$c" origin/main "$repo"
expect "check-on-main: an unknown commit fails" 1 \
    "$script" check-on-main 0123456789012345678901234567890123456789 origin/main "$repo"
expect "check-on-main: a missing main fails" 1 "$script" check-on-main "$a" origin/nothing "$repo"

# Only main's own line counts (its first parents): a commit of a work branch that was merged into
# main is an ancestor of main, but it was never main itself and is not released.
merged="$work/merged"
git init -q -b main "$merged"
git -C "$merged" commit -q --allow-empty -m M1
m1=$(git -C "$merged" rev-parse HEAD)
git -C "$merged" checkout -q -b work
git -C "$merged" commit -q --allow-empty -m W1
w1=$(git -C "$merged" rev-parse HEAD)
git -C "$merged" checkout -q main
git -C "$merged" commit -q --allow-empty -m M2
git -C "$merged" merge -q --no-ff -m "Merge work" work
mm=$(git -C "$merged" rev-parse HEAD)
expect "check-on-main: the merge commit on main" 0 "$script" check-on-main "$mm" main "$merged"
expect "check-on-main: an older commit of main's own line" 0 "$script" check-on-main "$m1" main "$merged"
expect "check-on-main: a merged work-branch commit fails" 1 "$script" check-on-main "$w1" main "$merged"
has "check-on-main: the failure says why" "$(cat "$work/stderr")" "first-parent"

# ---------------------------------------------------------------- notes
expect "notes: pre-release" 0 "$script" notes 0.4.1 true owner/repo
n=$out
for needle in "gitMedussa 0.4.1" "pre-release" "unsigned" "Privacy & Security" "Open Anyway" \
    "More info" "Run anyway" "Smart App Control" "gitmedussa-0.4.1-macos-arm64.dmg" \
    "gitmedussa-0.4.1-windows-x64-setup.exe" "gitmedussa-0.4.1-windows-arm64-setup.exe" \
    "SHA256SUMS" "https://github.com/owner/repo/blob/v0.4.1/docs/roadmap.md"; do
    has "notes: says '$needle'" "$n" "$needle"
done
expect "notes: release" 0 "$script" notes 1.2.0 false owner/repo
hasnt "notes: a 1.x release is not called a pre-release" "$out" "pre-release"
expect "notes: a bad pre-release value fails" 2 "$script" notes 0.4.1 maybe owner/repo

# ---------------------------------------------------------------- check-notes
# A release as GitHub returns it: the title, and a body that is the hand-written notes followed by
# the generated change notes.
release_json() { # release_json <title> <body>
    jq -n --arg n "$1" --arg b "$2" '{name: $n, body: $b}'
}
generated=$'## What\'s Changed\n* Some change by @someone in #1'
body="$("$script" notes 0.4.1 true owner/repo)"$'\n\n'"$generated"
expect "check-notes: the notes and the title" 0 "$script" check-notes 0.4.1 \
    <<<"$(release_json "gitMedussa 0.4.1" "$body")"
expect "check-notes: CRLF line ends are fine" 0 "$script" check-notes 0.4.1 \
    <<<"$(release_json "gitMedussa 0.4.1" "${body//$'\n'/$'\r\n'}")"
expect "check-notes: a wrong title fails" 1 "$script" check-notes 0.4.1 \
    <<<"$(release_json "gitMedussa 0.4.2" "$body")"
expect "check-notes: no title fails" 1 "$script" check-notes 0.4.1 <<<'{"body": "x"}'
expect "check-notes: only generated notes fail" 1 "$script" check-notes 0.4.1 \
    <<<"$(release_json "gitMedussa 0.4.1" "$generated")"
for needle in "unsigned" "Open Anyway" "Run anyway" "Smart App Control"; do
    expect "check-notes: notes without the '$needle' line fail" 1 "$script" check-notes 0.4.1 \
        <<<"$(release_json "gitMedussa 0.4.1" "$(grep -v "$needle" <<<"$body")")"
done

# ---------------------------------------------------------------- check-dist, sums
dist() { # dist <dir> <version>: the three installers as the build makes them
    rm -rf "$1"
    mkdir -p "$1"
    printf 'dmg %s' "$2" >"$1/gitmedussa-$2-macos-arm64.dmg"
    printf 'x64 %s' "$2" >"$1/gitmedussa-$2-windows-x64-setup.exe"
    printf 'arm %s' "$2" >"$1/gitmedussa-$2-windows-arm64-setup.exe"
}
d="$work/dist"
dist "$d" 0.4.1
expect "check-dist: the three installers" 0 "$script" check-dist 0.4.1 "$d"
expect "check-dist: installers of another version fail" 1 "$script" check-dist 0.4.2 "$d"
rm "$d/gitmedussa-0.4.1-windows-arm64-setup.exe"
expect "check-dist: a missing installer fails" 1 "$script" check-dist 0.4.1 "$d"
dist "$d" 0.4.1
: >"$d/gitmedussa-0.4.1-windows-x64-setup.exe"
expect "check-dist: an empty installer fails" 1 "$script" check-dist 0.4.1 "$d"
dist "$d" 0.4.1
echo x >"$d/setup.log"
expect "check-dist: an unexpected file fails" 1 "$script" check-dist 0.4.1 "$d"
expect "check-dist: a missing folder fails" 1 "$script" check-dist 0.4.1 "$work/nothing"

dist "$d" 0.4.1
expect "sums: writes SHA256SUMS" 0 "$script" sums "$d"
if [ "$(wc -l <"$d/SHA256SUMS" | tr -d ' ')" = 3 ]; then ok "sums: one line per installer"; else
    bad "sums: wanted 3 lines: $(cat "$d/SHA256SUMS")"; fi
has "sums: bare file names" "$(cat "$d/SHA256SUMS")" "  gitmedussa-0.4.1-macos-arm64.dmg"
if command -v sha256sum >/dev/null 2>&1; then check=(sha256sum -c); else check=(shasum -a 256 -c); fi
if (cd "$d" && "${check[@]}" SHA256SUMS >/dev/null 2>&1); then ok "sums: the checksums verify"; else
    bad "sums: the checksums do not verify"; fi
echo changed >>"$d/gitmedussa-0.4.1-macos-arm64.dmg"
if (cd "$d" && "${check[@]}" SHA256SUMS >/dev/null 2>&1); then bad "sums: a changed file still verifies"
else ok "sums: a changed file does not verify"; fi

# ---------------------------------------------------------------- existing
rel() { # rel <id> <tag> <draft>
    printf '{"id":%s,"tag_name":"%s","draft":%s,"prerelease":true,"assets":[]}' "$1" "$2" "$3"
}
expect "existing: no release" 0 "$script" existing v0.4.1 <<<"[]"
same "existing: nothing to delete" "$out" ""
expect "existing: releases of other tags only" 0 "$script" existing v0.4.1 \
    <<<"[$(rel 1 v0.4.2 false),$(rel 2 v0.4.10 true)]"
same "existing: other tags are left alone" "$out" ""
expect "existing: one draft" 0 "$script" existing v0.4.1 <<<"[$(rel 7 v0.4.1 true),$(rel 1 v0.4.2 false)]"
same "existing: the draft is to be deleted" "$out" "7"
expect "existing: drafts over two pages" 0 "$script" existing v0.4.1 \
    <<<"[$(rel 7 v0.4.1 true)][$(rel 9 v0.4.1 true)]"
same "existing: every draft of the tag" "$out" "$(printf '7\n9')"
expect "existing: a published release fails" 1 "$script" existing v0.4.1 <<<"[$(rel 3 v0.4.1 false)]"
has "existing: the failure says why" "$(cat "$work/stderr")" "already published"
expect "existing: a published release next to a draft fails" 1 "$script" existing v0.4.1 \
    <<<"[$(rel 7 v0.4.1 true),$(rel 3 v0.4.1 false)]"
same "existing: nothing to delete when it fails" "$out" ""
expect "existing: not JSON fails" 1 "$script" existing v0.4.1 <<<"<html>"

# ---------------------------------------------------------------- check-assets
asset() { printf '{"name":"%s","state":"%s","size":%s}' "$1" "${2:-uploaded}" "${3:-10}"; }
good_assets="$(asset gitmedussa-0.4.1-macos-arm64.dmg),$(asset gitmedussa-0.4.1-windows-x64-setup.exe),$(asset gitmedussa-0.4.1-windows-arm64-setup.exe),$(asset SHA256SUMS)"
expect "check-assets: the four files" 0 "$script" check-assets 0.4.1 <<<"{\"assets\":[$good_assets]}"
expect "check-assets: a missing SHA256SUMS fails" 1 "$script" check-assets 0.4.1 \
    <<<"{\"assets\":[$(asset gitmedussa-0.4.1-macos-arm64.dmg),$(asset gitmedussa-0.4.1-windows-x64-setup.exe),$(asset gitmedussa-0.4.1-windows-arm64-setup.exe)]}"
expect "check-assets: an extra file fails" 1 "$script" check-assets 0.4.1 \
    <<<"{\"assets\":[$good_assets,$(asset other.zip)]}"
expect "check-assets: an unfinished upload fails" 1 "$script" check-assets 0.4.1 \
    <<<"{\"assets\":[$(asset gitmedussa-0.4.1-macos-arm64.dmg starter),$(asset gitmedussa-0.4.1-windows-x64-setup.exe),$(asset gitmedussa-0.4.1-windows-arm64-setup.exe),$(asset SHA256SUMS)]}"
expect "check-assets: an empty file fails" 1 "$script" check-assets 0.4.1 \
    <<<"{\"assets\":[$(asset gitmedussa-0.4.1-macos-arm64.dmg uploaded 0),$(asset gitmedussa-0.4.1-windows-x64-setup.exe),$(asset gitmedussa-0.4.1-windows-arm64-setup.exe),$(asset SHA256SUMS)]}"

# ---------------------------------------------------------------- publish, with a fake gh
# The fake keeps the repository's releases in $FAKE_STATE (a JSON array) and logs every call.
bin="$work/bin"
mkdir -p "$bin"
cat >"$bin/gh" <<'EOF'
#!/usr/bin/env bash
echo "gh $*" >>"$FAKE_LOG"
state=$FAKE_STATE
save() { jq "$@" "$state" >"$state.new" && mv "$state.new" "$state"; }
if [ "$1" = api ]; then
    shift
    method=GET
    args=()
    while [ $# -gt 0 ]; do
        case "$1" in
            -X | --method) method=$2; shift 2 ;;
            --paginate) shift ;;
            -F) args+=("typed:$2"); shift 2 ;;
            -f) args+=("string:$2"); shift 2 ;;
            *) path=$1; shift ;;
        esac
    done
    case "$method $path" in
        "GET repos/owner/repo/releases?per_page=100")
            # Lag after the draft exists: the first reads that can see a draft may fail
            # (FAKE_LIST_ERROR), leave it out (FAKE_LIST_HIDE) or list it twice (FAKE_LIST_EXTRA).
            if jq -e 'any(.[]; .draft == true)' "$state" >/dev/null; then
                n=$(( $(cat "$state.listreads" 2>/dev/null || echo 0) + 1 ))
                echo "$n" >"$state.listreads"
                [ "$n" -le "${FAKE_LIST_ERROR:-0}" ] && { echo "HTTP 502" >&2; exit 1; }
                [ "$n" -le "${FAKE_LIST_HIDE:-0}" ] && { jq '[.[] | select(.draft != true)]' "$state"; exit 0; }
                [ "$n" -le "${FAKE_LIST_EXTRA:-0}" ] &&
                    { jq '. + [.[] | select(.draft == true) | .id += 1000]' "$state"; exit 0; }
                # The drafts this run deleted are still listed (FAKE_LIST_STALE_DELETED reads).
                [ "$n" -le "${FAKE_LIST_STALE_DELETED:-0}" ] && [ -f "$state.deleted" ] &&
                    { jq --slurpfile d "$state.deleted" '. + $d' "$state"; exit 0; }
                # Someone else's published release for the tag shows up (FAKE_LIST_PUBLISHED).
                [ -n "${FAKE_LIST_PUBLISHED:-}" ] &&
                    { jq '. + [{"id": 900, "tag_name": "v0.4.1", "draft": false, "prerelease": true, "assets": []}]' "$state"; exit 0; }
            fi
            cat "$state" ;;
        "GET repos/owner/repo/releases/tags/"*)
            # Lag after the publish step: not found (FAKE_TAGS_404) or still a draft (FAKE_TAGS_DRAFT).
            n=$(( $(cat "$state.tagreads" 2>/dev/null || echo 0) + 1 ))
            echo "$n" >"$state.tagreads"
            [ "$n" -le "${FAKE_TAGS_404:-0}" ] && { echo "HTTP 404: Not Found" >&2; exit 1; }
            if [ "$n" -le "${FAKE_TAGS_DRAFT:-0}" ]; then
                jq '[.[] | select(.draft == false)][0] | .draft = true' "$state"
                exit 0
            fi
            if [ -n "${FAKE_TAGS_OTHER_ID:-}" ]; then # another published release holds the tag
                jq '[.[] | select(.draft == false)][0] | .id += 500' "$state"
                exit 0
            fi
            t=${path#repos/owner/repo/releases/tags/}
            r=$(jq -e --arg t "$t" '[.[] | select(.tag_name == $t and .draft == false)][0]' "$state") ||
                { echo "HTTP 404: Not Found" >&2; exit 1; }
            echo "$r" ;;
        "GET repos/owner/repo/releases/"*)
            id=${path##*/}
            jq -e --argjson id "$id" '[.[] | select(.id == $id)][0]' "$state" ||
                { echo "HTTP 404: Not Found" >&2; exit 1; } ;;
        "DELETE repos/owner/repo/releases/"*)
            id=${path##*/}
            jq -e --argjson id "$id" 'any(.[]; .id == $id)' "$state" >/dev/null ||
                { echo "HTTP 404: Not Found" >&2; exit 1; }
            jq -c --argjson id "$id" '.[] | select(.id == $id)' "$state" >>"$state.deleted"
            save --argjson id "$id" '[.[] | select(.id != $id)]' ;;
        "PATCH repos/owner/repo/releases/"*)
            id=${path##*/}
            # The API wants a JSON boolean: -f would send the string "false".
            [ "${args[*]}" = typed:draft=false ] || { echo "fake gh: unexpected PATCH ${args[*]}" >&2; exit 1; }
            [ -n "${FAKE_PATCH_FAIL:-}" ] && { echo "HTTP 500" >&2; exit 1; }
            save --argjson id "$id" --arg drop "${FAKE_PATCH_DROP_ASSET:-}" \
                'map(if .id == $id then .draft = false | .assets |= map(select(.name != $drop)) else . end)'
            if [ -n "${FAKE_PATCH_BLANK:-}" ]; then echo "{}"; else # an answer that is not a release
                jq --argjson id "$id" '[.[] | select(.id == $id)][0]' "$state"
            fi ;;
        *) echo "fake gh: unexpected api call: $method $path" >&2; exit 1 ;;
    esac
    exit 0
fi
if [ "$1 $2" = "release create" ]; then
    shift 2
    tag="" files=() draft=false pre=false title="" body="" generate=false
    while [ $# -gt 0 ]; do
        case "$1" in
            --repo) shift 2 ;;
            --title) title=$2; shift 2 ;;
            --notes-file) body=$(cat "$2") || exit 1; shift 2 ;;
            --draft) draft=true; shift ;;
            --prerelease) pre=true; shift ;;
            --generate-notes) generate=true; shift ;;
            --verify-tag) shift ;;
            -*) echo "fake gh: unexpected flag $1" >&2; exit 1 ;;
            *) if [ -z "$tag" ]; then tag=$1; else files+=("$1"); fi; shift ;;
        esac
    done
    [ -n "${FAKE_CREATE_FAIL:-}" ] && { echo "HTTP 502: upload failed" >&2; exit 1; }
    jq -e --arg t "$tag" 'any(.[]; .tag_name == $t and .draft == false)' "$state" >/dev/null &&
        { echo "a release with the same tag name already exists: $tag" >&2; exit 1; }
    # Stand-ins for what the real tool might do wrong: drop the file's notes, change the title.
    [ -n "${FAKE_DROP_NOTES:-}" ] && body=""
    title=${FAKE_TITLE:-$title}
    [ "$generate" = true ] && body="$body"$'\n\n'"## What's Changed"$'\n'"* Some change by @someone in #1"
    # Someone moves the tag on GitHub while the release is being made.
    [ -n "${FAKE_MOVE_TAG:-}" ] && git --git-dir="$FAKE_REMOTE" tag -f "$tag" "$FAKE_MOVE_TAG" >/dev/null
    assets="[]"
    for f in "${files[@]}"; do
        name=$(basename "$f")
        [ "$name" = "${FAKE_DROP_ASSET:-}" ] && continue
        assets=$(jq --arg n "$name" '. + [{"name": $n, "state": "uploaded", "size": 10}]' <<<"$assets")
    done
    id=$(( $(jq '[.[].id] | max // 100' "$state") + 1 ))
    save --argjson id "$id" --arg t "$tag" --argjson d "$draft" --argjson p "$pre" --argjson a "$assets" \
        --arg n "$title" --arg b "$body" \
        '. + [{"id": $id, "tag_name": $t, "name": $n, "body": $b, "draft": $d, "prerelease": $p, "assets": $a}]'
    echo "https://github.com/owner/repo/releases/tag/untagged-$id"
    exit 0
fi
echo "fake gh: unexpected call: $*" >&2
exit 1
EOF
chmod +x "$bin/gh"
# A fake sleep: it logs the pause and returns at once, so the tests run without waiting. A script
# that waits more than 100 times is a loop without a bound: the fake stops it (its parent), so that
# such a fault fails the test instead of hanging the run.
cat >"$bin/sleep" <<'EOF'
#!/usr/bin/env bash
echo "sleep $*" >>"$FAKE_SLEEPS"
[ "$(wc -l <"$FAKE_SLEEPS")" -gt 100 ] && kill -TERM "$PPID"
exit 0
EOF
chmod +x "$bin/sleep"
# A fake mktemp: it logs its arguments, fails on the call numbered FAKE_MKTEMP_FAIL_ON, and is the real one
# otherwise.
cat >"$bin/mktemp" <<'EOF'
#!/usr/bin/env bash
echo "mktemp $*" >>"$FAKE_MKTEMPS"
[ "$(wc -l <"$FAKE_MKTEMPS")" -eq "${FAKE_MKTEMP_FAIL_ON:-0}" ] && { echo "mktemp: no space left" >&2; exit 1; }
PATH=${PATH#"$FAKE_BIN":}
exec mktemp "$@"
EOF
chmod +x "$bin/mktemp"
export FAKE_LOG="$work/gh.log" FAKE_STATE="$work/releases.json" FAKE_REMOTE="$remote"
export FAKE_SLEEPS="$work/sleeps.log" FAKE_MKTEMPS="$work/mktemps.log" FAKE_BIN="$bin"

# The remote's v0.4.1 tag points at $a; the release is built from $a.
dist "$d" 0.4.1
start() { # start <releases JSON>: a fresh fake repository and a fresh set of installers
    echo "$1" >"$FAKE_STATE"
    : >"$FAKE_LOG"
    : >"$FAKE_SLEEPS"
    : >"$FAKE_MKTEMPS"
    rm -f "$FAKE_STATE.listreads" "$FAKE_STATE.tagreads" "$FAKE_STATE.deleted"
    dist "$d" 0.4.1
}
count() { grep -c -- "$1" "$2" || true; } # count <pattern> <file>: the lines that match
# The reads of the list of releases and the reads of one release by its tag, in the fake's log.
list_calls() { count 'gh api --paginate' "$FAKE_LOG"; }
tag_calls() { count 'gh api repos/owner/repo/releases/tags/' "$FAKE_LOG"; }
patches() { count 'PATCH' "$FAKE_LOG"; }
sleeps() { count '^sleep' "$FAKE_SLEEPS"; }
# shellcheck disable=SC2329 # called through expect
publish() { PATH="$bin:$PATH" TMPDIR="${PUB_TMPDIR:-$suite_tmp}" "$script" publish v0.4.1 0.4.1 "${PRE:-true}" "${COMMIT:-$a}" owner/repo "$d" "$remote"; }
state() { jq -c "$@" "$FAKE_STATE"; }
log() { cat "$FAKE_LOG"; }

start "[]"
expect "publish: a first release" 0 publish
same "publish: one release, published" "$(state '[.[] | {tag_name, draft, prerelease}]')" \
    '[{"tag_name":"v0.4.1","draft":false,"prerelease":true}]'
same "publish: with the four files" "$(state '[.[0].assets[].name] | sort')" \
    '["SHA256SUMS","gitmedussa-0.4.1-macos-arm64.dmg","gitmedussa-0.4.1-windows-arm64-setup.exe","gitmedussa-0.4.1-windows-x64-setup.exe"]'
has "publish: created as a draft from the existing tag" "$(log)" "--draft"
has "publish: never makes a tag" "$(log)" "--verify-tag"
has "publish: generated change notes" "$(log)" "--generate-notes"
has "publish: marked pre-release" "$(log)" "--prerelease"
has "publish: titled with the version" "$(log)" "--title gitMedussa 0.4.1"
same "publish: the release's title" "$(state -r '.[0].name')" "gitMedussa 0.4.1"
has "publish: the hand-written notes are in the release" "$(state -r '.[0].body')" "Smart App Control"
has "publish: the generated notes follow" "$(state -r '.[0].body')" "## What's Changed"
if grep -n 'release create' "$FAKE_LOG" | cut -d: -f1 | head -n1 |
    { read -r c; p=$(grep -n 'PATCH' "$FAKE_LOG" | cut -d: -f1 | head -n1); [ -n "$c" ] && [ -n "$p" ] && [ "$c" -lt "$p" ]; }; then
    ok "publish: made public only after the files are attached"
else bad "publish: order of create and publish: $(log)"; fi

start "[]"
PRE=false expect "publish: a release that is not a pre-release" 0 publish
hasnt "publish: no pre-release flag" "$(log)" "--prerelease"

start "[$(rel 7 v0.4.1 true),$(rel 8 v0.4.1 true),$(rel 1 v0.4.0x false)]"
expect "publish: after a failed run left drafts" 0 publish
has "publish: the old draft is deleted" "$(log)" "-X DELETE repos/owner/repo/releases/7"
has "publish: every old draft is deleted" "$(log)" "-X DELETE repos/owner/repo/releases/8"
same "publish: the other release is untouched, the new one is public" \
    "$(state '[.[] | {id: (.id > 8), tag_name, draft}]')" \
    '[{"id":false,"tag_name":"v0.4.0x","draft":false},{"id":false,"tag_name":"v0.4.1","draft":false}]'

start "[$(rel 3 v0.4.1 false)]"
expect "publish: a published release is never touched" 1 publish
hasnt "publish: no draft made over it" "$(log)" "release create"
hasnt "publish: nothing deleted" "$(log)" "DELETE"
hasnt "publish: nothing edited" "$(log)" "PATCH"

start "[]"
FAKE_CREATE_FAIL=1 expect "publish: a failed upload fails" 1 publish
hasnt "publish: nothing made public after a failed upload" "$(log)" "PATCH"

start "[]"
FAKE_DROP_ASSET=SHA256SUMS expect "publish: a draft missing a file fails" 1 publish
hasnt "publish: an incomplete draft is not made public" "$(log)" "PATCH"
same "publish: the incomplete draft stays a draft" "$(state '[.[].draft]')" '[true]'

start "[]"
COMMIT=$b expect "publish: a tag that no longer points at the built commit fails" 1 publish
same "publish: no gh call when the tag moved" "$(log)" ""

start "[]"
rm "$d/gitmedussa-0.4.1-macos-arm64.dmg"
expect "publish: a missing installer fails" 1 publish
same "publish: no gh call without the installers" "$(log)" ""

start "[]"
FAKE_MOVE_TAG=$b expect "publish: a tag moved while the draft was made fails" 1 publish
hasnt "publish: a draft for a moved tag is not made public" "$(log)" "PATCH"
same "publish: the draft for a moved tag stays a draft" "$(state '[.[].draft]')" '[true]'
git --git-dir="$remote" tag -f v0.4.1 "$a" >/dev/null

start "[]"
FAKE_DROP_NOTES=1 expect "publish: a draft without the hand-written notes fails" 1 publish
hasnt "publish: a draft without the notes is not made public" "$(log)" "PATCH"

start "[]"
FAKE_TITLE="gitMedussa 0.4.2" expect "publish: a draft with a wrong title fails" 1 publish
hasnt "publish: a draft with a wrong title is not made public" "$(log)" "PATCH"

start "[]"
FAKE_PATCH_DROP_ASSET=SHA256SUMS expect "publish: a published release missing a file fails" 1 publish
has "publish: the read-back of the published release says why" "$(cat "$work/stderr")" "does not hold"

start "[]"
FAKE_PATCH_FAIL=1 expect "publish: a failed publish step fails" 1 publish
has "publish: and says the release is still a draft" "$(cat "$work/stderr")" "publishing the draft 101 failed; it is still a draft"
same "publish: and the release is not read by tag" "$(tag_calls)" "0"
same "publish: the release stays a draft" "$(state '[.[].draft]')" '[true]'

# ---------------------------------------------------------------- publish: the read-backs retry
# GitHub can answer a read a moment after a write as if the write had not happened (release 0.5.1:
# the list did not show the draft two seconds after it was made). Each read-back polls: up to 10
# tries, 3 seconds apart, and only the end of the tries is a failure. Counts: the first list call
# is the one before the draft exists, so n tries of the second read make n + 1 list calls.
start "[]"
FAKE_LIST_HIDE=3 expect "retry: a draft the list shows from the fourth read on" 0 publish
same "retry: the list was read 1 + 4 times" "$(list_calls)" "5"
same "retry: it paused three times, 3 seconds each" "$(grep -c '^sleep 3$' "$FAKE_SLEEPS")" "3"
same "retry: the release was made public once" "$(patches)" "1"
same "retry: and is public" "$(state '[.[].draft]')" '[false]'
has "retry: each wait says what it waits for" "$out" "release: the draft of v0.4.1 is not listed yet (found none); waiting 3 s before try 2 of 10"

start "[]"
FAKE_LIST_HIDE=9999 expect "retry: a draft the list never shows fails" 1 publish
has "retry: and says it" "$(cat "$work/stderr")" "release: wanted exactly one draft for v0.4.1, found: none; read 10 times, 3 s apart"
same "retry: after 10 reads (1 + 10 list calls, bounded)" "$(list_calls)" "11"
same "retry: with 9 pauses of 3 seconds (27 s)" "$(grep -c '^sleep 3$' "$FAKE_SLEEPS")" "9"
same "retry: no pause after the last try" "$(sleeps)" "9"
same "retry: nothing was made public" "$(patches)" "0"
same "retry: the draft stays a draft" "$(state '[.[].draft]')" '[true]'

# Two drafts that this run did not delete are not lag (a second run, or a draft made by hand): fail at once.
start "[]"
FAKE_LIST_EXTRA=9999 expect "retry: two drafts fail at once" 1 publish
has "retry: naming both" "$(cat "$work/stderr")" "release: wanted exactly one draft for v0.4.1, found: 101 1101; two drafts are not lag, so there is no retry. Nothing is public: re-run the failed jobs (every draft of the tag is deleted first)."
same "retry: after one read (1 + 1 list calls)" "$(list_calls)" "2"
same "retry: without a pause" "$(sleeps)" "0"
same "retry: nothing was made public (two drafts)" "$(patches)" "0"

# The drafts this run deleted can still be listed beside the new one: that is lag, they are left out.
start "[$(rel 7 v0.4.1 true),$(rel 8 v0.4.1 true)]"
FAKE_LIST_STALE_DELETED=9 expect "stale: deleted drafts still listed beside the new one succeed" 0 publish
same "stale: no pause needed" "$(sleeps)" "0"
same "stale: made public once" "$(patches)" "1"
same "stale: only the new release is left, public" "$(state '[.[] | {draft}]')" '[{"draft":false}]'

# A published release for the tag that shows up while polling is no lag: stop at once.
start "[]"
FAKE_LIST_PUBLISHED=1 expect "published: a published release in the list stops the run" 1 publish
has "published: and says so" "$(cat "$work/stderr")" "already published"
same "published: after one read (1 + 1 list calls)" "$(list_calls)" "2"
same "published: without a pause" "$(sleeps)" "0"
same "published: nothing was made public" "$(patches)" "0"

start "[]"
FAKE_LIST_ERROR=2 expect "retry: a list call that errors twice counts as tries and recovers" 0 publish
same "retry: one release, public" "$(state '[.[].draft]')" '[false]'
same "retry: the list was read 1 + 3 times" "$(list_calls)" "4"

start "[]"
FAKE_LIST_ERROR=9999 expect "retry: a list call that always errors fails" 1 publish
has "retry: with the plain message" "$(cat "$work/stderr")" "release: cannot list the releases; tried 10 times, 3 s apart"
same "retry: after the bounded tries" "$(list_calls)" "11"
same "retry: nothing was made public (list errors)" "$(patches)" "0"

start "[]"
FAKE_TAGS_404=2 expect "retry: a published release not found twice after the publish step" 0 publish
same "retry: read three times by its tag" "$(tag_calls)" "3"
same "retry: the publish step ran once" "$(patches)" "1"
has "retry: the wait says what it waits for" "$out" "release: the published release of v0.4.1 is not readable yet (HTTP 404: Not Found"

start "[]"
FAKE_TAGS_DRAFT=2 expect "retry: a release that still reads as a draft twice" 0 publish
same "retry: read three times by its tag (draft)" "$(tag_calls)" "3"
same "retry: the publish step ran once (draft)" "$(patches)" "1"

start "[]"
FAKE_TAGS_404=9999 expect "retry: a release never readable by its tag fails" 1 publish
has "retry: and says the release is public" "$(cat "$work/stderr")" "release: the release v0.4.1 is public: the publish step answered that it was published, but reading it by its tag could not confirm it after 10 reads, 3 s apart: HTTP 404: Not Found. Check the release page by hand;"
hasnt "retry: and does not hedge" "$(cat "$work/stderr")" "may already be public"
same "retry: read 10 times (bounded)" "$(tag_calls)" "10"
same "retry: with 9 pauses" "$(sleeps)" "9"
same "retry: the publish step was sent once, never repeated" "$(patches)" "1"

start "[]"
FAKE_TAGS_DRAFT=9999 expect "retry: a release that always reads as a draft fails" 1 publish
has "retry: with the same message" "$(cat "$work/stderr")" "release: the release v0.4.1 is public: the publish step answered"
same "retry: read 10 times (draft, bounded)" "$(tag_calls)" "10"

# When the publish step's own answer cannot be read as the published release, the message hedges.
start "[]"
FAKE_PATCH_BLANK=1 FAKE_TAGS_404=9999 expect "patch: an answer that is not the release, and no read by tag, fails" 1 publish
has "patch: and says the release may already be public" "$(cat "$work/stderr")" "release: the published release of v0.4.1 could not be confirmed after 10 reads, 3 s apart: HTTP 404: Not Found. The publish step was sent but its answer did not show a published release, so the release may already be public: check the release page by hand;"
same "patch: sent once" "$(patches)" "1"
start "[]"
FAKE_PATCH_BLANK=1 FAKE_TAGS_404=2 expect "patch: an answer that is not the release is no harm when the read by tag works" 0 publish

# Another published release under the tag is a fault, not lag: no retry.
start "[]"
FAKE_TAGS_OTHER_ID=1 expect "other: the tag reads as another release fails at once" 1 publish
has "other: and names both" "$(cat "$work/stderr")" "release: reading v0.4.1 by its tag gave release 601, not the draft 101 that was published; another release holds the tag. The publish step answered that the draft was published, so the release is public: check the release page by hand."
same "other: one read by tag" "$(tag_calls)" "1"
same "other: without a pause" "$(sleeps)" "0"
same "other: the publish step was sent once" "$(patches)" "1"
start "[]"
FAKE_PATCH_BLANK=1 FAKE_TAGS_OTHER_ID=1 expect "other: the same, when the publish answer was not the release" 1 publish
has "other: then the message hedges" "$(cat "$work/stderr")" "release: reading v0.4.1 by its tag gave release 601, not the draft 101 that was published; another release holds the tag. The publish step was sent but its answer did not show a published release, so the release may already be public: check the release page by hand."
same "other: one read by tag (hedged)" "$(tag_calls)" "1"
same "other: no pause (hedged)" "$(sleeps)" "0"

start "[]"
FAKE_PATCH_DROP_ASSET=SHA256SUMS expect "retry: a published release that keeps missing a file fails" 1 publish
has "retry: naming the file check" "$(cat "$work/stderr")" "does not hold"
same "retry: read 10 times (assets, bounded)" "$(tag_calls)" "10"

# The count and the pause can be set; a value that is not a whole number in range is replaced by the default.
start "[]"
RELEASE_READ_TRIES=3 RELEASE_READ_PAUSE=7 FAKE_LIST_HIDE=9999 expect "env: three tries fail when the draft never shows" 1 publish
same "env: 1 + 3 list calls" "$(list_calls)" "4"
same "env: two pauses of 7 seconds" "$(grep -c '^sleep 7$' "$FAKE_SLEEPS")" "2"
same "env: and no other pause" "$(sleeps)" "2"

start "[]"
RELEASE_READ_TRIES=3 RELEASE_READ_PAUSE=7 FAKE_TAGS_404=9999 expect "env: three tries by tag" 1 publish
same "env: three reads by tag" "$(tag_calls)" "3"
same "env: two pauses by tag" "$(grep -c '^sleep 7$' "$FAKE_SLEEPS")" "2"

start "[]"
RELEASE_READ_TRIES=1 FAKE_LIST_HIDE=9999 expect "env: one try is one read and no pause" 1 publish
same "env: 1 + 1 list calls" "$(list_calls)" "2"
same "env: no pause" "$(sleeps)" "0"

start "[]"
RELEASE_READ_PAUSE=0 FAKE_LIST_HIDE=2 expect "env: a pause of 0 does not sleep" 0 publish
same "env: no sleep call" "$(sleeps)" "0"

for bad_tries in abc 0 -2 "" 1.5 "1;x" 1000 08; do
    start "[]"
    RELEASE_READ_TRIES=$bad_tries FAKE_LIST_HIDE=9999 expect "env: tries '$bad_tries' falls back to 10" 1 publish
    same "env: tries '$bad_tries' reads 1 + 10 times" "$(list_calls)" "11"
    has "env: tries '$bad_tries' says so" "$(cat "$work/stderr")" "RELEASE_READ_TRIES"
done
for bad_pause in abc -1 "" 2.5 "1;x" 1000; do
    start "[]"
    RELEASE_READ_PAUSE=$bad_pause FAKE_LIST_HIDE=9999 expect "env: pause '$bad_pause' falls back to 3" 1 publish
    same "env: pause '$bad_pause' sleeps 3 seconds, 9 times" "$(grep -c '^sleep 3$' "$FAKE_SLEEPS")" "9"
    has "env: pause '$bad_pause' says so" "$(cat "$work/stderr")" "RELEASE_READ_PAUSE"
done

start "[]"
expect "publish: a tag that is not v + version fails" 1 \
    env PATH="$bin:$PATH" TMPDIR="$suite_tmp" "$script" publish v0.4.1 0.4.2 true "$a" owner/repo "$d" "$remote"
expect "publish: a bad repository name fails" 1 \
    env PATH="$bin:$PATH" TMPDIR="$suite_tmp" "$script" publish v0.4.1 0.4.1 true "$a" 'owner/repo;x' "$d" "$remote"
same "publish: no gh call on bad arguments" "$(log)" ""

# ---------------------------------------------------------------- publish: temporary files
fresh="$work/fresh"
mkdir "$fresh"
start "[]"
PUB_TMPDIR=$fresh expect "temp: a successful publish exits 0" 0 publish
same "temp: and prints nothing on standard error" "$(cat "$work/stderr")" ""
same "temp: and leaves nothing in the temporary folder" "$(ls -A "$fresh")" ""
start "[]"
PUB_TMPDIR=$fresh FAKE_LIST_HIDE=9999 expect "temp: a failed publish exits 1" 1 publish
same "temp: and leaves nothing in the temporary folder either" "$(ls -A "$fresh")" ""
start "[]"
PUB_TMPDIR=$work/none expect "temp: no temporary folder fails" 1 publish
has "temp: with a clear message" "$(cat "$work/stderr")" "release: cannot create a temporary file; nothing is public"
same "temp: before any change on GitHub" "$(log)" ""
# Every temporary file is made in the TMPDIR of the run (a bare mktemp ignores it on macOS).
start "[]"
PUB_TMPDIR=$fresh expect "temp: a publish with a logged mktemp" 0 publish
same "temp: two temporary files were made" "$(count '^mktemp' "$FAKE_MKTEMPS")" "2"
same "temp: both in the TMPDIR of the run" "$(count "^mktemp $fresh/" "$FAKE_MKTEMPS")" "2"
# A path from the caller's environment is never removed: the script sets its own two names first.
for var in ERR_FILE NOTES_FILE; do
    for nth in 1 2; do
        start "[]"
        echo victim >"$work/victim"
        export "$var=$work/victim"
        FAKE_MKTEMP_FAIL_ON=$nth expect "temp: $var from the environment, temporary file $nth fails" 1 publish
        unset "$var"
        if [ -f "$work/victim" ]; then ok "temp: the file named by $var is still there"
        else bad "temp: the file named by $var was removed"; fi
    done
done
for nth in 1 2; do
    start "[]"
    FAKE_MKTEMP_FAIL_ON=$nth expect "temp: the temporary file number $nth cannot be made" 1 publish
    has "temp: number $nth fails with a clear message" "$(cat "$work/stderr")" "release: cannot create a temporary file; nothing is public"
    same "temp: number $nth fails before any change on GitHub" "$(log)" ""
    same "temp: number $nth leaves nothing behind" "$(ls -A "$suite_tmp")" ""
done

# ---------------------------------------------------------------- usage
expect "an unknown command fails" 2 "$script" frobnicate

same "the suite left nothing in its private temporary folder" "$(ls -A "$suite_tmp")" ""

exit "$failed"
