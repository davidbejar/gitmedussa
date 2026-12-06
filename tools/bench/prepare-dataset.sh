#!/bin/bash
# Prepares the benchmark dataset: the synthetic 100,000-commit repository (docs/benchmarks/README.md).
#
#   tools/bench/prepare-dataset.sh [--dir DIR] [--name NAME] [--commits N] [--expect-head SHA]
#                                  [--generator PATH] [--diff-fixtures | --refs-fixtures] [--print-default-dir]
#
#   --dir DIR          Where the dataset is kept (default: a cache folder outside the repository,
#                      see --print-default-dir). It is reused when it is there and its head is right.
#   --name NAME        The dataset name written to the results (default synthetic-100k).
#   --commits N        A smaller dataset, for testing the script. Without it the generator makes the
#                      whole synthetic-100k, and the head must be the known one (below).
#   --expect-head SHA  The head the dataset must have. Default for synthetic-100k:
#                      8542cb6c07617ff2992d57d6dcbdb2ea58f98612. Without --commits it is always checked.
#   --generator PATH   A program called as `PATH <new-folder> [--commits N]` that writes the repository
#                      (default: crates/gitmedussa-testrepo, built here with cargo, about 11 s to run).
#   --diff-fixtures    The diff benchmark's dataset: the same 100,000 commits with two commits of large
#                      files on top (the generator's --diff-fixtures). Its name is synthetic-100k-diff
#                      by default, its folder is next to the plain dataset's, and its known head is
#                      ce40372fb268ab1410f8afe2cd4542285325c1af. The plain dataset never has them.
#   --refs-fixtures    The refs dataset, recorded and never gated: the plain 100,000-commit history with
#                      500 branches, 500 tags, two remotes and 5 stashes added by add-refs.py. Its
#                      name is synthetic-100k-refs, its folder is next to the plain dataset's, and its
#                      head is the plain one (main does not move), so its refs are checked too
#                      (add-refs.py --verify), also when it is reused. Not with --diff-fixtures.
#   --refs-tool PATH   A program called as `PATH <folder>` instead of add-refs.py (for tests).
#   --print-default-dir  Print the default folder (of the diff or refs dataset after its option) and exit.
#
# stdout: `key=value` lines (dataset_dir, dataset_name, dataset_commits, dataset_head,
# dataset_commit_graph, dataset_refs, dataset_reused). Everything else goes to stderr. dataset_dir is a path under
# the home folder: it is for the caller to use, never to write into a committed file.
#
# The dataset is generated into a fresh sibling folder and moved into place only when it passed the
# checks (head, commit-graph file), so an interrupted run leaves no half-made dataset. A folder that
# is there but wrong is never deleted: the script stops and says what to remove.
#
# Exit codes: 0 ready; 1 failed or the folder is not usable; 2 bad usage.

set -u

HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)
KNOWN_HEAD=8542cb6c07617ff2992d57d6dcbdb2ea58f98612
KNOWN_DIFF_HEAD=ce40372fb268ab1410f8afe2cd4542285325c1af

FIXTURES=0
REFS=0
default_dir() {
  local base name=synthetic-100k
  [ $FIXTURES -eq 1 ] && name=synthetic-100k-diff
  [ $REFS -eq 1 ] && name=synthetic-100k-refs
  if [ -n "${XDG_CACHE_HOME:-}" ]; then base=$XDG_CACHE_HOME
  elif [ "$(uname -s)" = Darwin ]; then base=$HOME/Library/Caches
  else base=$HOME/.cache; fi
  echo "$base/gitmedussa/bench/$name"
}

DIR=""; NAME=""; COMMITS=""; EXPECT=""; GENERATOR=""; PRINT_DIR=0; REFS_TOOL=""
while [ $# -gt 0 ]; do
  case "$1" in
    --dir) [ $# -ge 2 ] || { echo "--dir needs a value" >&2; exit 2; }; DIR=$2; shift ;;
    --name) [ $# -ge 2 ] || { echo "--name needs a value" >&2; exit 2; }; NAME=$2; shift ;;
    --commits) [ $# -ge 2 ] || { echo "--commits needs a value" >&2; exit 2; }; COMMITS=$2; shift ;;
    --expect-head) [ $# -ge 2 ] || { echo "--expect-head needs a value" >&2; exit 2; }; EXPECT=$2; shift ;;
    --generator) [ $# -ge 2 ] || { echo "--generator needs a value" >&2; exit 2; }; GENERATOR=$2; shift ;;
    --diff-fixtures) FIXTURES=1 ;;
    --refs-fixtures) REFS=1 ;;
    --refs-tool) [ $# -ge 2 ] || { echo "--refs-tool needs a value" >&2; exit 2; }; REFS_TOOL=$2; shift ;;
    --print-default-dir) PRINT_DIR=1 ;;
    -h|--help) sed -n '2,38p' "$0"; exit 0 ;;
    *) echo "unknown option: $1 (try --help)" >&2; exit 2 ;;
  esac
  shift
done
[ $FIXTURES -eq 1 ] && [ $REFS -eq 1 ] && { echo "--diff-fixtures and --refs-fixtures cannot go together" >&2; exit 2; }
[ $PRINT_DIR -eq 1 ] && { default_dir; exit 0; }
[ -n "$NAME" ] || { NAME=synthetic-100k; [ $FIXTURES -eq 1 ] && NAME=synthetic-100k-diff; [ $REFS -eq 1 ] && NAME=synthetic-100k-refs; }
[ -n "$REFS_TOOL" ] || REFS_TOOL="$HERE/add-refs.py"
case "$COMMITS" in *[!0-9]*) echo "--commits must be a whole number" >&2; exit 2 ;; esac
[ -n "$DIR" ] || DIR=$(default_dir)
if [ -z "$COMMITS" ] && [ -z "$EXPECT" ]; then
  EXPECT=$KNOWN_HEAD
  [ $FIXTURES -eq 1 ] && EXPECT=$KNOWN_DIFF_HEAD
fi

fail() { echo "STOP: $*" >&2; exit 1; }

# The commit-graph file is what keeps the history load fast; the generator writes it.
# The refs of the refs dataset: the counts and the clean tree, by add-refs.py itself.
has_refs() {
  [ $REFS -eq 0 ] || "$REFS_TOOL" "$1" --verify --expect-head "${EXPECT:-$(git -C "$1" rev-parse HEAD)}" >/dev/null
}

has_commit_graph() {
  [ -f "$1/.git/objects/info/commit-graph" ] || [ -f "$1/.git/objects/info/commit-graphs/commit-graph-chain" ]
}

report() {  # $1 folder, $2 reused (true|false)
  local head count
  head=$(git -C "$1" rev-parse HEAD 2>/dev/null) || fail "cannot read the head of the dataset"
  count=$(git -C "$1" rev-list --branches --remotes --tags HEAD --count 2>/dev/null) || fail "cannot count the commits of the dataset"
  echo "dataset_dir=$DIR"
  echo "dataset_name=$NAME"
  echo "dataset_commits=$count"
  echo "dataset_head=$head"
  echo "dataset_commit_graph=true"
  echo "dataset_refs=$([ $REFS -eq 1 ] && echo true || echo false)"
  echo "dataset_reused=$2"
}

check_head() {  # $1 folder
  local head
  head=$(git -C "$1" rev-parse HEAD 2>/dev/null) || return 1
  [ -z "$EXPECT" ] || [ "$head" = "$EXPECT" ]
}

if [ -e "$DIR" ]; then
  if [ -d "$DIR" ] && [ -z "$(ls -A "$DIR" 2>/dev/null)" ]; then
    rmdir "$DIR" || fail "cannot use the empty folder $DIR"
  elif [ -d "$DIR/.git" ] && git -C "$DIR" rev-parse HEAD >/dev/null 2>&1; then
    check_head "$DIR" || fail "the dataset in $DIR has head $(git -C "$DIR" rev-parse HEAD), not the expected head ${EXPECT}. It is stale or another dataset: remove it yourself, or give another --dir. Nothing was changed."
    has_commit_graph "$DIR" || fail "the dataset in $DIR has no commit-graph file. Remove it yourself and run again to make it afresh. Nothing was changed."
    has_refs "$DIR" || fail "the dataset in $DIR does not have the refs of the refs dataset (or its tree is not clean). Remove it yourself and run again to make it afresh. Nothing was changed."
    echo "Reusing the dataset in $DIR" >&2
    report "$DIR" true
    exit 0
  else
    fail "$DIR exists and is not a Git repository made by the generator. Remove it yourself, or give another --dir. Nothing was changed."
  fi
fi

if [ -z "$GENERATOR" ]; then
  RUSTUP_DIR="${RUSTUP_HOME:-$HOME/.rustup}"
  for d in "$RUSTUP_DIR"/toolchains/stable-*/bin; do
    if [ -x "$d/cargo" ]; then PATH="$d:$PATH"; export PATH; break; fi
  done
  command -v cargo >/dev/null 2>&1 || [ ! -x "$HOME/.cargo/bin/cargo" ] || PATH="$HOME/.cargo/bin:$PATH"
  command -v cargo >/dev/null 2>&1 || fail "cargo not found"
  echo "Building the dataset generator (cargo build --release --locked -p gitmedussa-testrepo)" >&2
  (cd "$REPO" && cargo build --release --locked -p gitmedussa-testrepo) >&2 || fail "the generator did not build"
  GENERATOR="$REPO/target/release/gitmedussa-testrepo"
fi
[ -x "$GENERATOR" ] || fail "the generator $GENERATOR is not an executable file"

PARENT=$(dirname "$DIR")
mkdir -p "$PARENT" || fail "cannot create $PARENT"
NEW="$DIR.new-$$"
[ ! -e "$NEW" ] || fail "$NEW is in the way"
discard() { [ -n "$NEW" ] && [ -d "$NEW" ] && rm -rf "$NEW"; }  # only the folder this run made
trap discard EXIT

echo "Generating the dataset (a few seconds to a minute) into a fresh folder next to $DIR" >&2
GEN_ARGS=()
[ -n "$COMMITS" ] && GEN_ARGS+=(--commits "$COMMITS")
[ $FIXTURES -eq 1 ] && GEN_ARGS+=(--diff-fixtures)
"$GENERATOR" "$NEW" ${GEN_ARGS[@]+"${GEN_ARGS[@]}"} >&2 || fail "the generator failed"
check_head "$NEW" || fail "the generated dataset has head $(git -C "$NEW" rev-parse HEAD 2>/dev/null), not the expected head ${EXPECT}: the generator or its seed changed. The dataset was not kept."
if [ $REFS -eq 1 ]; then
  echo "Adding the refs (a few seconds to a minute)" >&2
  "$REFS_TOOL" "$NEW" --expect-head "${EXPECT:-$(git -C "$NEW" rev-parse HEAD)}" >&2 || fail "adding the refs failed. The dataset was not kept."
  has_refs "$NEW" || fail "the dataset has not the refs it should have. The dataset was not kept."
fi
has_commit_graph "$NEW" || fail "the generated dataset has no commit-graph file. The dataset was not kept."
mv "$NEW" "$DIR" || fail "cannot move the dataset into $DIR"
NEW=""
report "$DIR" false
exit 0
