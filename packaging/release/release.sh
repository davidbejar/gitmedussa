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
#       release and never creates a tag.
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
https://github.com/$repo/blob/v$version/docs/project/roadmap.md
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

    local list drafts id
    list=$(gh api --paginate "repos/$repo/releases?per_page=100") || fail "cannot list the releases"
    drafts=$(existing "$tag" <<<"$list") || exit 1
    for id in $drafts; do
        echo "release: deleting the draft $id of $tag left by an earlier run"
        gh api -X DELETE "repos/$repo/releases/$id" || fail "cannot delete the draft $id"
    done

    local files=() f flags=()
    NOTES_FILE=$(mktemp)
    trap 'rm -f "$NOTES_FILE"' EXIT
    notes "$version" "$pre" "$repo" >"$NOTES_FILE"
    for f in $(installers "$version") SHA256SUMS; do files+=("$dir/$f"); done
    [ "$pre" = true ] && flags+=(--prerelease)
    echo "release: creating a draft for $tag"
    gh release create "$tag" "${files[@]}" --repo "$repo" --draft --verify-tag \
        --title "$(title "$version")" --notes-file "$NOTES_FILE" --generate-notes ${flags[@]+"${flags[@]}"} ||
        fail "creating the draft failed; nothing is public. Re-run the failed jobs."

    list=$(gh api --paginate "repos/$repo/releases?per_page=100") || fail "cannot list the releases"
    drafts=$(existing "$tag" <<<"$list") || exit 1
    [ -n "$drafts" ] && [ "$(wc -l <<<"$drafts" | tr -d ' ')" = 1 ] ||
        fail "wanted exactly one draft for $tag, found: $(tr '\n' ' ' <<<"$drafts")"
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
    gh api -X PATCH "repos/$repo/releases/$id" -F draft=false >/dev/null ||
        fail "publishing the draft $id failed; it is still a draft. Re-run the failed jobs."

    local final
    final=$(gh api "repos/$repo/releases/tags/$tag") || fail "cannot read the published release $tag"
    jq -e --argjson id "$id" '.id == $id and .draft == false' >/dev/null <<<"$final" ||
        fail "the release of $tag is not the published draft $id"
    check_assets "$version" <<<"$final" || exit 1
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
