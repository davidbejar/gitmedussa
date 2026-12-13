#!/usr/bin/env bash
# The logic of the release workflow (.github/workflows/release.yml), kept out of the YAML so that
# it can be tested (packaging/release/test-release.sh). See docs/development/packaging.md.
#
#   release.sh check-tag <tag> <Cargo.toml>
#       The tag is v<major>.<minor>.<patch>, equals v + the [workspace.package] version, and is
#       0.4.1 or later. Prints `version=<v>` and `prerelease=true|false` (below 1.0.0: true).
#   release.sh tag-commit <tag> <remote> [<expected commit>]
#       Prints the commit the tag names on the remote (an annotated tag is peeled). Fails when the
#       remote has no such tag, or when it names another commit than the expected one.
#   release.sh check-on-main <commit> <main ref> [<repository>]
#       The commit is on main's own line: the main ref or one of its first parents. A commit of a
#       work branch that was merged into main is not.
#   release.sh notes <version> <prerelease> <owner/repo>
#       Prints the release notes written by hand; GitHub appends its generated change notes.
#   release.sh check-dist <version> <folder>
#       The folder holds exactly the three installers of the version, none of them empty.
#   release.sh sums <folder>
#       Writes <folder>/SHA256SUMS for the three installers (bare file names).
#   release.sh existing <tag>    (reads the repository's releases as JSON on standard input)
#       Fails when a published release has the tag. Prints the ids of the tag's drafts.
#   release.sh check-assets <version>    (reads one release as JSON on standard input)
#       The release holds exactly the three installers and SHA256SUMS, all uploaded, none empty.
#   release.sh check-notes <version>    (reads one release as JSON on standard input)
#       The release is titled `gitMedussa <version>` and its notes hold the hand-written lines on
#       unsigned installers (whatever GitHub appends after them).
#   release.sh publish <tag> <version> <prerelease> <commit> <owner/repo> <folder> [<remote>]
#       The whole release, with `gh`: deletes every draft of the tag (a failed run leaves one; a
#       draft made by hand for the tag goes too), creates a draft from the existing tag with the
#       four files, checks the draft's files, title and notes, and only then makes it public. Never touches a published
#       release and never creates a tag. The two reads right after a write (the list that must show
#       the new draft, the release by tag after it was made public) can answer late, so each polls:
#       RELEASE_READ_TRIES tries (default 10, 1 to 100), RELEASE_READ_PAUSE seconds apart (default 3,
#       0 to 60). A value that is not a whole number in range is replaced by the default.
#
# Exit codes: 0 done, 1 a check failed, 2 wrong usage.
set -u

TAG_RE='^v(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$'
VERSION_RE='^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$'
COMMIT_RE='^[0-9a-f]{40}$'
REPO_RE='^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$'
# Releases start at 0.4.1. The tag v0.4.0 is older than this workflow and is never released.
MIN_MAJOR=0 MIN_MINOR=4 MIN_PATCH=1

fail() { echo "release: $*" >&2; exit 1; }
usage() { echo "release: usage: $*" >&2; exit 2; }

installers() { # installers <version>: the three file names, one per line
    printf '%s\n' "gitmedussa-$1-macos-arm64.dmg" "gitmedussa-$1-windows-x64-setup.exe" \
        "gitmedussa-$1-windows-arm64-setup.exe"
}

valid_tag() { [[ $1 =~ $TAG_RE ]]; }

check_tag() {
    [ $# -eq 2 ] || usage "check-tag <tag> <Cargo.toml>"
    local tag=$1 toml=$2 version
    valid_tag "$tag" || fail "'$tag' is not a version tag (v<major>.<minor>.<patch>, digits only)"
    [ -f "$toml" ] || fail "no $toml"
    version=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p;}' "$toml")
    [ -n "$version" ] || fail "no [workspace.package] version in $toml"
    [ "$tag" = "v$version" ] || fail "the tag $tag does not match the version $version in $toml"
    [[ $version =~ $VERSION_RE ]] || fail "'$version' is not a release version"
    local major=${BASH_REMATCH[1]} minor=${BASH_REMATCH[2]} patch=${BASH_REMATCH[3]}
    if [ "$major" -lt "$MIN_MAJOR" ] ||
        { [ "$major" -eq "$MIN_MAJOR" ] && [ "$minor" -lt "$MIN_MINOR" ]; } ||
        { [ "$major" -eq "$MIN_MAJOR" ] && [ "$minor" -eq "$MIN_MINOR" ] && [ "$patch" -lt "$MIN_PATCH" ]; }; then
        fail "$version is older than $MIN_MAJOR.$MIN_MINOR.$MIN_PATCH, the first version this workflow releases"
    fi
    echo "version=$version"
    if [ "$major" -eq 0 ]; then echo "prerelease=true"; else echo "prerelease=false"; fi
}

tag_commit() {
    [ $# -ge 2 ] && [ $# -le 3 ] || usage "tag-commit <tag> <remote> [<expected commit>]"
    local tag=$1 remote=$2 expected=${3:-} refs commit
    valid_tag "$tag" || fail "'$tag' is not a version tag"
    # All tags, filtered here: with a pattern, git leaves out the peeled line of an annotated tag.
    refs=$(git ls-remote --tags "$remote") || fail "cannot read the tags of $remote"
    # An annotated tag has a second line, refs/tags/<tag>^{}, naming the commit.
    commit=$(awk -v r="refs/tags/$tag^{}" '$2 == r { print $1 }' <<<"$refs")
    [ -n "$commit" ] || commit=$(awk -v r="refs/tags/$tag" '$2 == r { print $1 }' <<<"$refs")
    [ -n "$commit" ] || fail "the remote has no tag $tag"
    [[ $commit =~ $COMMIT_RE ]] || fail "the tag $tag names '$commit', not a commit"
    if [ -n "$expected" ] && [ "$commit" != "$expected" ]; then
        fail "the tag $tag now names $commit, not $expected (was it moved?)"
    fi
    echo "$commit"
}

check_on_main() {
    [ $# -ge 2 ] && [ $# -le 3 ] || usage "check-on-main <commit> <main ref> [<repository>]"
    local commit=$1 main=$2 repo=${3:-.}
    git -C "$repo" rev-parse --verify -q "$main^{commit}" >/dev/null || fail "no $main here"
    git -C "$repo" cat-file -e "$commit^{commit}" 2>/dev/null || fail "no commit $commit here"
    local full
    full=$(git -C "$repo" rev-parse "$commit^{commit}") || fail "no commit $commit here"
    # Main's own line only: GitHub's merge commits and squashed commits are on it, the commits of
    # a merged work branch are not.
    git -C "$repo" rev-list --first-parent "$main" | grep -qx "$full" ||
        fail "the commit $commit is not on the first-parent line of $main: tag a commit of main itself"
}

title() { echo "gitMedussa $1"; }

# The hand-written lines on unsigned installers, one per line. The notes print them and
# check-notes looks for each in the release before it is made public.
unsigned_lines() {
    cat <<'EOF'
The installers carry no publisher signature, so macOS and Windows warn before the first start.
**macOS:** open the dmg and drag gitMedussa to Applications, then open gitMedussa. macOS refuses to open it: close the dialog. Open System Settings, then Privacy & Security, and click **Open Anyway** next to the message about gitMedussa. Confirm, then click **Open**.
**Windows:** if SmartScreen shows "Windows protected your PC", click **More info**, then **Run anyway**. Setup installs for the current user and needs no administrator rights.
If Windows Smart App Control is on, it blocks unsigned installers such as these and offers no "Run anyway".
EOF
}

notes() {
    [ $# -eq 3 ] || usage "notes <version> <prerelease> <owner/repo>"
    local version=$1 pre=$2 repo=$3 f
    case "$pre" in true | false) ;; *) usage "notes: <prerelease> is true or false" ;; esac
    local files=()
    while IFS= read -r f; do files+=("$f"); done < <(installers "$version")
    echo "gitMedussa $version, built from the tag v$version."
    if [ "$pre" = true ]; then
        echo
        echo "This is a pre-release: versions below 1.0.0 are early versions and may change a lot."
    fi
    cat <<EOF

## Files

- \`${files[0]}\`: macOS on Apple Silicon, macOS 27 or later.
- \`${files[1]}\`: Windows on x64.
- \`${files[2]}\`: Windows on ARM64.
- \`SHA256SUMS\`: the SHA-256 checksums of the three files.

gitMedussa uses the Git installed on the computer; it does not bring its own.

## The installers are unsigned
EOF
    local line
    while IFS= read -r line; do printf '\n%s\n' "$line"; done < <(unsigned_lines)
    cat <<EOF

The project's plan and the outcome of each iteration:
https://github.com/$repo/blob/v$version/docs/roadmap.md
EOF
}

check_dist() {
    [ $# -eq 2 ] || usage "check-dist <version> <folder>"
    local version=$1 dir=$2 f have want
    [ -d "$dir" ] || fail "no folder $dir"
    want=$(installers "$version" | sort)
    have=$(cd "$dir" && for f in * .*; do [ -e "$f" ] && [ "$f" != . ] && [ "$f" != .. ] && echo "$f"; done | sort)
    [ "$have" = "$want" ] || fail "$dir holds: $(tr '\n' ' ' <<<"$have"); wanted exactly: $(tr '\n' ' ' <<<"$want")"
    for f in $want; do
        [ -f "$dir/$f" ] && [ -s "$dir/$f" ] || fail "$dir/$f is empty or not a file"
    done
}

sums() {
    [ $# -eq 1 ] || usage "sums <folder>"
    local dir=$1 tool=(sha256sum) names=() f
    command -v sha256sum >/dev/null 2>&1 || tool=(shasum -a 256)
    for f in "$dir"/gitmedussa-*; do [ -f "$f" ] && names+=("${f##*/}"); done
    [ ${#names[@]} -gt 0 ] || fail "no installer in $dir"
    (cd "$dir" && "${tool[@]}" "${names[@]}" >SHA256SUMS) || fail "cannot write $dir/SHA256SUMS"
}

existing() {
    [ $# -eq 1 ] || usage "existing <tag>"
    local tag=$1 all published ids id
    all=$(jq -s 'add // []') || fail "the list of releases is not JSON"
    published=$(jq --arg t "$tag" '[.[] | select(.tag_name == $t and .draft != true)] | length' <<<"$all") ||
        fail "the list of releases is not a list of releases"
    [ "$published" -eq 0 ] ||
        fail "a release for $tag is already published; it is never overwritten (see docs/development/packaging.md)"
    ids=$(jq -r --arg t "$tag" '.[] | select(.tag_name == $t and .draft == true) | .id' <<<"$all") ||
        fail "the list of releases is not a list of releases"
    for id in $ids; do
        [[ $id =~ ^[0-9]+$ ]] || fail "a release id is not a number: $id"
    done
    [ -z "$ids" ] || echo "$ids"
}

check_assets() {
    [ $# -eq 1 ] || usage "check-assets <version>"
    local want
    want=$(installers "$1" | jq -R . | jq -s '. + ["SHA256SUMS"] | sort')
    jq -e --argjson want "$want" \
        '([.assets[].name] | sort) == $want and all(.assets[]; .state == "uploaded" and .size > 0)' \
        >/dev/null || fail "the release does not hold exactly $(tr -d '\n ' <<<"$want"), all uploaded"
}

check_notes() {
    [ $# -eq 1 ] || usage "check-notes <version>"
    local json name body line
    json=$(cat)
    name=$(jq -r '.name // ""' <<<"$json") || fail "the release is not JSON"
    [ "$name" = "$(title "$1")" ] || fail "the release is titled '$name', not '$(title "$1")'"
    body=$(jq -r '.body // ""' <<<"$json" | tr -d '\r')
    while IFS= read -r line; do
        [[ $body == *"$line"* ]] || fail "the release notes lack the line: $line"
    done < <(unsigned_lines)
}

# read_setting <variable name> <default> <min> <max>: the value of the environment variable, or the
# default when it is unset, not a plain whole number (digits only, no sign, no leading zero) or out
# of range. A bad value is reported on standard error, so that the log shows the default in use.
read_setting() {
    local name=$1 def=$2 min=$3 max=$4 value
    [ -n "${!name+set}" ] || { echo "$def"; return; }
    value=${!name}
    if [[ $value =~ ^(0|[1-9][0-9]{0,3})$ ]] && [ "$value" -ge "$min" ] && [ "$value" -le "$max" ]; then
        echo "$value"
    else
        echo "release: $name='$value' is not a whole number from $min to $max; using $def" >&2
        echo "$def"
    fi
}

# wait_to_retry <what is not there yet> <try that just failed> <tries> <pause>: says what it waits
# for, then waits.
wait_to_retry() {
    echo "release: $1; waiting $4 s before try $(($2 + 1)) of $3"
    [ "$4" -eq 0 ] || sleep "$4"
}

# one_line: standard input on one line, without the ends.
one_line() { tr '\n' ' ' | sed 's/^ *//; s/ *$//'; }

# published_problem <tag> <draft id> <version>    (the release read by its tag, as JSON on stdin)
# Prints nothing when it is the published draft with its four files. Otherwise prints why and fails:
# with 1 when waiting may help (still a draft, a file not there yet), with 2 when it is another
# release (a different id is no lag: a lagging read shows an older state of the same release).
published_problem() {
    local tag=$1 id=$2 version=$3 json problem seen
    json=$(cat)
    seen=$(jq -r '.id // empty' <<<"$json" 2>/dev/null)
    if [ -n "$seen" ] && [ "$seen" != "$id" ]; then
        echo "reading $tag by its tag gave release $seen, not the draft $id that was published; another release holds the tag"
        return 2
    fi
    jq -e '.draft == false' >/dev/null 2>&1 <<<"$json" ||
        { echo "the release of $tag is not the published draft $id"; return 1; }
    problem=$(check_assets "$version" <<<"$json" 2>&1) || { echo "${problem#release: }"; return 1; }
}

publish() {
    [ $# -ge 6 ] && [ $# -le 7 ] ||
        usage "publish <tag> <version> <prerelease> <commit> <owner/repo> <folder> [<remote>]"
    local tag=$1 version=$2 pre=$3 commit=$4 repo=$5 dir=$6 remote=${7:-origin}
    valid_tag "$tag" || fail "'$tag' is not a version tag"
    [ "$tag" = "v$version" ] || fail "the tag $tag is not v$version"
    case "$pre" in true | false) ;; *) fail "<prerelease> is true or false, not '$pre'" ;; esac
    [[ $commit =~ $COMMIT_RE ]] || fail "'$commit' is not a full commit id"
    [[ $repo =~ $REPO_RE ]] || fail "'$repo' is not owner/repo"

    check_dist "$version" "$dir"
    tag_commit "$tag" "$remote" "$commit" >/dev/null
    sums "$dir"
    echo "release: SHA256SUMS"
    cat "$dir/SHA256SUMS"

    # Two temporary files, made before anything changes on GitHub; the one trap removes what exists.
    # (A bare mktemp ignores TMPDIR on macOS, hence the template.)
    # Both names are cleared first: a value from the caller's environment must never be removed.
    NOTES_FILE="" ERR_FILE=""
    trap 'rm -f "${NOTES_FILE:-}" "${ERR_FILE:-}"' EXIT
    NOTES_FILE=$(mktemp "${TMPDIR:-/tmp}/release-notes.XXXXXX") ||
        fail "cannot create a temporary file; nothing is public"
    ERR_FILE=$(mktemp "${TMPDIR:-/tmp}/release-err.XXXXXX") ||
        fail "cannot create a temporary file; nothing is public"

    local list drafts id deleted=" "
    list=$(gh api --paginate "repos/$repo/releases?per_page=100") || fail "cannot list the releases"
    drafts=$(existing "$tag" <<<"$list") || exit 1
    for id in $drafts; do
        echo "release: deleting the draft $id of $tag left by an earlier run"
        gh api -X DELETE "repos/$repo/releases/$id" || fail "cannot delete the draft $id"
        deleted="$deleted$id "
    done

    local files=() f flags=()
    notes "$version" "$pre" "$repo" >"$NOTES_FILE"
    for f in $(installers "$version") SHA256SUMS; do files+=("$dir/$f"); done
    [ "$pre" = true ] && flags+=(--prerelease)
    echo "release: creating a draft for $tag"
    gh release create "$tag" "${files[@]}" --repo "$repo" --draft --verify-tag \
        --title "$(title "$version")" --notes-file "$NOTES_FILE" --generate-notes ${flags[@]+"${flags[@]}"} ||
        fail "creating the draft failed; nothing is public. Re-run the failed jobs."

    # The list can lag behind the creation: read it up to $tries times until it shows exactly one
    # draft for the tag. None is the lag, and so is a failing call (a bounded retry of a read costs
    # nothing). A draft this run deleted above can still be listed: it is left out, not counted. Two
    # other drafts (a second run, a draft made by hand) and a published release for the tag are no
    # lag: the run stops at once. Nothing is sent while polling.
    local tries pause try=1 count problem found kept did
    tries=$(read_setting RELEASE_READ_TRIES 10 1 100)
    pause=$(read_setting RELEASE_READ_PAUSE 3 0 60)
    while :; do
        if list=$(gh api --paginate "repos/$repo/releases?per_page=100"); then
            drafts=$(existing "$tag" <<<"$list") || exit 1
            kept=""
            for did in $drafts; do
                case "$deleted" in *" $did "*) continue ;; esac
                kept="$kept$did"$'\n'
            done
            drafts=${kept%$'\n'}
            count=$(grep -c . <<<"$drafts" || true)
            [ "$count" -eq 1 ] && break
            found=$(one_line <<<"$drafts")
            [ "$count" -eq 0 ] ||
                fail "wanted exactly one draft for $tag, found: $found; two drafts are not lag, so there is no retry. Nothing is public: re-run the failed jobs (every draft of the tag is deleted first)."
            [ "$try" -lt "$tries" ] ||
                fail "wanted exactly one draft for $tag, found: none; read $tries times, $pause s apart"
            wait_to_retry "the draft of $tag is not listed yet (found none)" "$try" "$tries" "$pause"
        else
            [ "$try" -lt "$tries" ] || fail "cannot list the releases; tried $tries times, $pause s apart"
            wait_to_retry "the list of releases could not be read" "$try" "$tries" "$pause"
        fi
        try=$((try + 1))
    done
    id=$drafts

    local draft
    draft=$(gh api "repos/$repo/releases/$id") || fail "cannot read the draft $id"
    check_assets "$version" <<<"$draft" || exit 1
    check_notes "$version" <<<"$draft" || exit 1
    jq -e --argjson p "$pre" '.draft == true and .prerelease == $p' >/dev/null <<<"$draft" ||
        fail "the draft $id is not a draft with prerelease=$pre"
    # The tag must still name the commit that was built.
    tag_commit "$tag" "$remote" "$commit" >/dev/null

    echo "release: publishing the draft $id"
    local patched public=false
    patched=$(gh api -X PATCH "repos/$repo/releases/$id" -F draft=false) ||
        fail "publishing the draft $id failed; it is still a draft. Re-run the failed jobs."
    # The answer of the step itself: when it shows the release public, say so if the read by tag fails.
    jq -e --argjson id "$id" '.id == $id and .draft == false' >/dev/null 2>&1 <<<"$patched" && public=true

    # The release by tag can lag behind the publish step the same way: not found, or still a draft.
    # The step is sent once and never repeated; only the read is. A different release id is no lag
    # (a lagging read shows an older state of the same release): the run stops at once.
    local final reason status
    try=1
    while :; do
        if final=$(gh api "repos/$repo/releases/tags/$tag" 2>"$ERR_FILE"); then
            reason=$(published_problem "$tag" "$id" "$version" <<<"$final")
            status=$?
            [ "$status" -eq 0 ] && break
            if [ "$status" -eq 2 ]; then
                if [ "$public" = true ]; then
                    fail "$reason. The publish step answered that the draft was published, so the release is public: check the release page by hand."
                fi
                fail "$reason. The publish step was sent but its answer did not show a published release, so the release may already be public: check the release page by hand."
            fi
            problem="not confirmed yet ($reason)"
        else
            reason=$(one_line <"$ERR_FILE")
            problem="not readable yet (${reason:-no answer})"
        fi
        if [ "$try" -ge "$tries" ]; then
            if [ "$public" = true ]; then
                fail "the release $tag is public: the publish step answered that it was published, but reading it by its tag could not confirm it after $tries reads, $pause s apart: $reason. Check the release page by hand; a re-run stops at \"already published\" and changes nothing."
            fi
            fail "the published release of $tag could not be confirmed after $tries reads, $pause s apart: $reason. The publish step was sent but its answer did not show a published release, so the release may already be public: check the release page by hand; a re-run stops at \"already published\" if it is."
        fi
        wait_to_retry "the published release of $tag is $problem" "$try" "$tries" "$pause"
        try=$((try + 1))
    done
    echo "release: published $tag"
}

cmd=${1:-}
[ $# -gt 0 ] && shift
case "$cmd" in
    check-tag) check_tag "$@" ;;
    tag-commit) tag_commit "$@" ;;
    check-on-main) check_on_main "$@" ;;
    notes) notes "$@" ;;
    check-dist) check_dist "$@" ;;
    sums) sums "$@" ;;
    existing) existing "$@" ;;
    check-assets) check_assets "$@" ;;
    check-notes) check_notes "$@" ;;
    publish) publish "$@" ;;
    *) usage "release.sh check-tag|tag-commit|check-on-main|notes|check-dist|sums|existing|check-assets|check-notes|publish ... (see the header)" ;;
esac
