#!/usr/bin/python3
"""Turns the plain synthetic history into the refs data set (synthetic-100k-refs).

    tools/bench/add-refs.py DIR [--branches N] [--remote-branches N] [--tags N] [--paired N]
                                [--second-remote-branches N] [--stashes N]
    tools/bench/add-refs.py DIR --verify [the same options]

The history, `main` and the head do not change: no commit is added to any branch. What is added:

- local branches, up to --branches (default 500) in all, in folders (some two deep) and a few without;
- the remote `origin` (a URL that is never contacted) with --remote-branches (default 500)
  remote-tracking branches: --paired (default 400) of them are the upstream of a local branch of
  the same name, at varied distances (equal, ahead, behind, both, some far apart); the rest have no
  local branch;
- a second remote, `forks/team-blue`, with a few branches;
- --tags (default 500) tags, lightweight and annotated, version-like names and a few others;
- 5 stashes: one with untracked files, one whose base commit is on no branch.

The tool refuses any folder that is not a fresh plain data set (the expected head, the generator's
synthetic identity on the root commit, no remote, no foreign tag or ref), before it writes anything.
--expect-head SHA names another head, for small test data sets.

The refs the plain generator made on remotes and tags are replaced (the local branches already hold
every commit, so nothing is lost). The working tree and the index stay clean. Everything is
deterministic: fixed dates, a fixed sequence of choices, synthetic identities on `example.invalid`.

--verify checks a finished data set (counts, remotes, stashes, clean tree) and exits 1 with a reason.
stdout: `key=value` lines. Exit codes: 0 done; 1 failed; 2 bad usage.
"""
import argparse
import os
import re
import subprocess
import sys
import tempfile

ORIGIN = "origin"
SECOND = "forks/team-blue"
ORIGIN_URL = "https://example.invalid/gitmedussa/synthetic.git"
SECOND_URL = "https://example.invalid/forks/team-blue.git"
IDENT_NAME = "Bench Fixture"
IDENT_EMAIL = "bench-fixture@example.invalid"
TAGGER_NAME = "Release Bot"
TAGGER_EMAIL = "release-bot@example.invalid"
EPOCH = 1735689600  # 2025-01-01T00:00:00Z

FOLDERS = ["feature", "fix", "chore", "docs", "spike", "release", "hotfix", "refactor", "perf", "ci", "test", "experiment"]
AREAS = ["sidebar", "graph", "diff", "blame", "theme", "layout", "refs", "toolbar", "search", "settings", "stash", "history"]
FLAT = ["develop", "staging", "next", "backlog", "wip", "legacy", "gh-pages", "sandbox"]
REMOTE_FOLDERS = ["dependabot/cargo", "renovate", "contrib", "ext", "bot"]
NON_VERSION_TAGS = ["baseline", "nightly-2025-03-01", "before-refactor", "deploy/prod-2025-04", "legacy-import", "stable", "latest", "bench/base"]
NEAR = [1, 2, 3, 4, 5, 6, 8, 10, 13, 17, 25, 40]
FAR = [300, 700, 1500, 3000]
# One cycle of twenty distance categories; walked with a stride of 7 so neighbours differ.
CYCLE = ["equal"] * 4 + ["ahead"] * 4 + ["behind"] * 4 + ["both"] * 4 + ["far_ahead", "far_behind", "far_both", "far_both"]


class Fail(Exception):
    pass


class Lcg:
    """A small deterministic sequence (no dependence on the Python version's random module)."""

    def __init__(self, seed):
        self.s = seed & 0xFFFFFFFFFFFFFFFF

    def next(self, n):
        self.s = (self.s * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF
        return (self.s >> 33) % n


class Repo:
    def __init__(self, path):
        self.path = path
        self.env = dict(
            os.environ,
            GIT_CONFIG_GLOBAL=os.devnull,
            GIT_CONFIG_NOSYSTEM="1",
            GIT_AUTHOR_NAME=IDENT_NAME,
            GIT_AUTHOR_EMAIL=IDENT_EMAIL,
            GIT_COMMITTER_NAME=IDENT_NAME,
            GIT_COMMITTER_EMAIL=IDENT_EMAIL,
        )

    def git(self, *args, **kw):
        env = dict(self.env, **kw.get("env", {}))
        p = subprocess.run(
            ["git", "-C", self.path] + list(args),
            input=kw.get("input"), env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            universal_newlines=True, check=False,
        )
        if p.returncode != 0 and not kw.get("ok"):
            raise Fail("git %s failed: %s" % (" ".join(args[:3]), p.stderr.strip()))
        return p.stdout.rstrip("\n") if p.returncode == 0 else None

    def lines(self, *args, **kw):
        out = self.git(*args, **kw)
        return out.split("\n") if out else []

    def refs(self, pattern):
        return self.lines("for-each-ref", "--format=%(refname)", pattern)


# ----------------------------------------------------------------------------------------------
# Verify
# ----------------------------------------------------------------------------------------------
def counts(repo):
    heads = repo.refs("refs/heads")
    origin = repo.refs("refs/remotes/" + ORIGIN)
    second = repo.refs("refs/remotes/" + SECOND)
    tags = repo.refs("refs/tags")
    kinds = repo.lines("for-each-ref", "--format=%(objecttype)", "refs/tags")
    stashes = repo.lines("stash", "list")
    paired = repo.lines("config", "--get-regexp", r"^branch\..*\.remote$", ok=True)
    return {
        "branches": len(heads),
        "origin_branches": len([r for r in origin if not r.endswith("/HEAD")]),
        "second_remote_branches": len(second),
        "tags": len(tags),
        "annotated_tags": kinds.count("tag"),
        "stashes": len(stashes),
        "paired": len(paired),
    }


def verify(repo, want, expect_head):
    recognise_done(repo, expect_head)
    got = counts(repo)
    for key in ("branches", "origin_branches", "second_remote_branches", "tags", "stashes", "paired"):
        if got[key] != want[key]:
            raise Fail("the refs data set has %d %s, expected %d" % (got[key], key.replace("_", " "), want[key]))
    if got["annotated_tags"] == 0 or got["annotated_tags"] == got["tags"]:
        raise Fail("the tags are not a mix of annotated and lightweight ones")
    remotes = sorted(repo.lines("remote"))
    if remotes != sorted([ORIGIN, SECOND]):
        raise Fail("the remotes are %s, expected %s and %s" % (remotes, ORIGIN, SECOND))
    if repo.git("status", "--porcelain"):
        raise Fail("the working tree is not clean")
    return got


# ----------------------------------------------------------------------------------------------
# Recognition: only a fresh plain data set is touched, and every check comes before the first write.
# ----------------------------------------------------------------------------------------------
KNOWN_HEAD = "8542cb6c07617ff2992d57d6dcbdb2ea58f98612"
GENERATOR_TAG = re.compile(r"^v\d+\.\d+\.\d+$")


def common_signs(repo, expect_head):
    head = repo.git("rev-parse", "HEAD")
    if head != expect_head:
        raise Fail("the head is %s, not the expected %s: this is not the data set to change (use --expect-head for a test data set)" % (head, expect_head))
    roots = repo.lines("log", "--max-parents=0", "--format=%ae", "HEAD")
    if not roots or any("@example." not in e for e in roots):
        raise Fail("the root commit has no synthetic identity of the generator: this is not a generated data set")


def recognise_plain(repo, expect_head):
    """Refuses unless the folder looks like the plain generator's output: the expected head, the
    synthetic identity on the root, no remote, no upstream setting, no stash, and only the refs the
    generator makes (local branches, origin branches, v1.2.3 tags)."""
    common_signs(repo, expect_head)
    if repo.lines("remote"):
        raise Fail("the repository has a remote: it is not a fresh plain data set")
    if repo.lines("config", "--local", "--get-regexp", r"^(remote|branch)\.", ok=True):
        raise Fail("the repository configuration has remote or branch settings: it is not a fresh plain data set")
    for ref in repo.lines("for-each-ref", "--format=%(refname)"):
        if ref.startswith("refs/heads/") or ref.startswith("refs/remotes/%s/" % ORIGIN):
            continue
        if ref.startswith("refs/tags/") and GENERATOR_TAG.match(ref[len("refs/tags/"):]):
            continue
        raise Fail("the repository has the ref %s, which the generator does not make: it is not a fresh plain data set" % ref)


def recognise_done(repo, expect_head):
    """The same signs for a finished data set: the two remotes with our URLs, and no foreign ref."""
    common_signs(repo, expect_head)
    for name, url in ((ORIGIN, ORIGIN_URL), (SECOND, SECOND_URL)):
        if repo.git("config", "--local", "remote.%s.url" % name, ok=True) != url:
            raise Fail("the remote %s is not the data set's: it is not a refs data set" % name)
    for ref in repo.lines("for-each-ref", "--format=%(refname)"):
        if not ref.startswith(("refs/heads/", "refs/tags/", "refs/stash", "refs/remotes/%s/" % ORIGIN, "refs/remotes/%s/" % SECOND)):
            raise Fail("the repository has the ref %s, which the data set does not have" % ref)


# ----------------------------------------------------------------------------------------------
# History
# ----------------------------------------------------------------------------------------------
class History:
    def __init__(self, repo):
        self.order = []
        self.parents = {}
        self.children = {}
        for line in repo.lines("rev-list", "--parents", "--topo-order", "--branches", "HEAD"):
            fields = line.split()
            self.order.append(fields[0])
            self.parents[fields[0]] = fields[1:]
        for sha in self.order:
            for p in self.parents[sha]:
                self.children.setdefault(p, []).append(sha)
        self.head = repo.git("rev-parse", "HEAD")
        chain, sha = [], self.head
        while sha:
            chain.append(sha)
            sha = self.parents[sha][0] if self.parents[sha] else None
        self.chain = chain[::-1]  # oldest first
        main = set(self.chain)
        reach = set(repo.lines("rev-list", "HEAD"))
        self.on_main = reach
        self.unmerged = []
        for ref, sha in (line.split() for line in repo.lines("for-each-ref", "--format=%(refname) %(objectname)", "refs/heads")):
            if sha not in reach:
                self.unmerged.append(sha)
        del main

    def ancestor(self, sha, steps):
        prev = None
        for _ in range(steps):
            ps = self.parents[sha]
            if not ps:
                break
            prev, sha = sha, ps[0]
        return sha, prev

    def descendant(self, sha, steps):
        for _ in range(steps):
            kids = self.children.get(sha)
            if not kids:
                break
            sha = kids[0]
        return sha


def distance(repo, local, remote):
    a, b = repo.git("rev-list", "--left-right", "--count", "%s...%s" % (local, remote)).split()
    return int(a), int(b)


def category_of(ahead, behind):
    if ahead == 0 and behind == 0:
        return "equal"
    if behind == 0:
        return "ahead"
    if ahead == 0:
        return "behind"
    return "both"


# ----------------------------------------------------------------------------------------------
# Names
# ----------------------------------------------------------------------------------------------
class Namer:
    def __init__(self, existing, rng):
        self.used = set(existing)
        self.prefixes = set()
        for n in existing:
            parts = n.split("/")
            for i in range(1, len(parts)):
                self.prefixes.add("/".join(parts[:i]))
        self.rng = rng

    def ok(self, name):
        if name in self.used or name in self.prefixes:
            return False
        parts = name.split("/")
        return not any("/".join(parts[:i]) in self.used for i in range(1, len(parts)))

    def take(self, name):
        if not self.ok(name):
            return False
        self.used.add(name)
        parts = name.split("/")
        for i in range(1, len(parts)):
            self.prefixes.add("/".join(parts[:i]))
        return True

    def local(self, k):
        r = self.rng
        for _ in range(1000):
            num = 20000 + r.next(70000)
            area = AREAS[r.next(len(AREAS))]
            folder = FOLDERS[r.next(len(FOLDERS))]
            form = r.next(20)
            if form < 9:
                name = "%s/%s/gm-%d-%s" % (folder, area, num, AREAS[r.next(len(AREAS))])
            elif form < 18:
                name = "%s/gm-%d-%s" % (folder, num, area)
            else:
                name = "release/%d.%d" % (1 + r.next(5), r.next(30))
            if self.take(name):
                return name
        raise Fail("cannot find a free branch name")

    def flat(self):
        for name in FLAT:
            if self.take(name):
                return name
        return None

    def remote_only(self):
        r = self.rng
        for _ in range(1000):
            name = "%s/%s-%d" % (REMOTE_FOLDERS[r.next(len(REMOTE_FOLDERS))], AREAS[r.next(len(AREAS))], 100 + r.next(9000))
            if self.take(name):
                return name
        raise Fail("cannot find a free remote branch name")


def version_names(count):
    """Version-like names in release order: v1.0.0 up, release candidates before some minors."""
    names, major, minor = [], 1, 0
    pattern = [1, 3, 2, 4, 1, 2]
    while len(names) < count:
        if minor > 0 or major > 1:
            for rc in range(1, 1 + (1 + (minor % 3 == 0))):
                names.append("v%d.%d.0-rc.%d" % (major, minor, rc))
        for patch in range(pattern[(major + minor) % len(pattern)]):
            names.append("v%d.%d.%d" % (major, minor, patch))
        minor += 1
        if minor > 24:
            major, minor = major + 1, 0
    return names[:count]


# ----------------------------------------------------------------------------------------------
# Stashes
# ----------------------------------------------------------------------------------------------
class Stasher:
    def __init__(self, repo, tmp):
        self.repo = repo
        self.tmp = tmp
        self.n = 0

    def tree(self, base_tree, changes):
        """A tree made from base_tree (or from nothing) with {path: blob} set; no repository index is touched."""
        self.n += 1
        index = os.path.join(self.tmp, "index-%d" % self.n)
        env = {"GIT_INDEX_FILE": index}
        if base_tree:
            self.repo.git("read-tree", base_tree, env=env)
        for path, blob in sorted(changes.items()):
            self.repo.git("update-index", "--add", "--cacheinfo", "100644,%s,%s" % (blob, path), env=env)
        return self.repo.git("write-tree", env=env)

    def blob(self, text):
        return self.repo.git("hash-object", "-w", "--stdin", input=text)

    def commit(self, tree, parents, message, when):
        env = {"GIT_AUTHOR_DATE": "%d +0000" % when, "GIT_COMMITTER_DATE": "%d +0000" % when}
        args = ["commit-tree", tree]
        for p in parents:
            args += ["-p", p]
        return self.repo.git(*args, "-m", message, env=env)

    def stash(self, base, label, message, when, staged=False, untracked=False):
        repo = self.repo
        base_tree = repo.git("rev-parse", base + "^{tree}")
        files = repo.lines("ls-tree", "-r", "--name-only", base_tree)
        path = files[0] if files else "stash-notes.txt"
        old = repo.git("cat-file", "blob", "%s:%s" % (base, path), ok=True) if files else ""
        subject = repo.git("log", "-1", "--format=%h %s", base)
        index_tree = base_tree
        if staged:
            index_tree = self.tree(base_tree, {path: self.blob(old + "\nstaged change for %s\n" % label)})
        work_tree = self.tree(base_tree if not staged else index_tree, {path: self.blob(old + "\nlocal edit for %s\n" % label)})
        idx = self.commit(index_tree, [base], "index on %s: %s" % (label, subject), when)
        parents = [base, idx]
        if untracked:
            notes = self.blob("scratch notes\n")
            env_file = self.blob("EXAMPLE=1\n")
            utree = self.tree(None, {"scratch/notes.txt": notes, "local.env": env_file})
            parents.append(self.commit(utree, [], "untracked files on %s: %s" % (label, subject), when))
        sha = self.commit(work_tree, parents, message, when)
        repo.git("stash", "store", "-m", message, sha, env={"GIT_COMMITTER_DATE": "%d +0000" % when})
        return sha


# ----------------------------------------------------------------------------------------------
# Generate
# ----------------------------------------------------------------------------------------------
def generate(repo, want, expect_head):
    recognise_plain(repo, expect_head)
    if repo.git("status", "--porcelain"):
        raise Fail("the working tree is not clean")
    hist = History(repo)
    n_all = len(hist.order)
    if int(repo.git("rev-list", "--branches", "HEAD", "--count")) != int(
        repo.git("rev-list", "--branches", "--remotes", "--tags", "HEAD", "--count")
    ):
        raise Fail("some commits are reachable only from remotes or tags: replacing them would lose history")
    if n_all < 2:
        raise Fail("the history is too short")
    rng = Lcg(20261206)
    existing = [r[len("refs/heads/"):] for r in repo.refs("refs/heads")]
    if len(existing) > want["branches"]:
        raise Fail("the repository already has %d local branches, more than %d" % (len(existing), want["branches"]))
    if want["paired"] > want["branches"] or want["paired"] > want["origin_branches"]:
        raise Fail("--paired is larger than the branch counts")

    # Local branches.
    namer = Namer(existing, rng)
    heads = dict((r[len("refs/heads/"):], s) for r, s in (line.split() for line in repo.lines("for-each-ref", "--format=%(refname) %(objectname)", "refs/heads")))
    new = want["branches"] - len(existing)
    flats = min(5, new)
    for i in range(new):
        name = namer.flat() if i < flats else None
        if name is None:
            name = namer.local(i)
        heads[name] = hist.order[rng.next(n_all)]
    local_names = sorted(heads)
    new_names = [n for n in local_names if n not in existing]

    # Which locals have an upstream, and at what distance.
    pairable = [n for n in local_names if n != "main"]
    chosen = ["main"] if "main" in heads else []
    need = want["paired"] - len(chosen)
    total = len(pairable)
    picked = 0
    for i, name in enumerate(pairable):
        if (i + 1) * need // total > i * need // total:
            chosen.append(name)
            picked += 1
    paired = sorted(chosen)[: want["paired"]]
    remote_tip = {}
    mix_wanted = {}
    for k, name in enumerate(paired):
        cat = CYCLE[(k * 7) % len(CYCLE)]
        mix_wanted[name] = cat
        remote_tip[name] = pick_remote_tip(repo, hist, heads[name], cat, rng)
    for _ in range(want["origin_branches"] - len(paired)):
        name = namer.remote_only()
        remote_tip[name] = hist.order[rng.next(n_all)]

    # Second remote.
    second = {}
    names2 = ["main"] + ["feature/%s-%d" % (AREAS[i % len(AREAS)], 300 + i * 17) for i in range(want["second_remote_branches"] - 1)]
    for name in names2[: want["second_remote_branches"]]:
        second[name] = hist.order[rng.next(n_all)] if name != "main" else hist.chain[max(0, len(hist.chain) - 1 - rng.next(40))]

    # Tags.
    nonv = min(len(NON_VERSION_TAGS), want["tags"] // 10)
    versions = version_names(want["tags"] - nonv)
    tag_targets = {}
    chain = hist.chain
    for k, name in enumerate(versions):
        lo = k * len(chain) // len(versions)
        hi = max(lo + 1, (k + 1) * len(chain) // len(versions))
        tag_targets[name] = chain[min(len(chain) - 1, lo + rng.next(hi - lo))]
    for name in NON_VERSION_TAGS[:nonv]:
        tag_targets[name] = hist.order[rng.next(n_all)]
    tag_refs = {}
    annotated = []
    stash_dir = tempfile.mkdtemp(prefix="add-refs-")
    for k, name in enumerate(sorted(tag_targets)):
        sha = tag_targets[name]
        if (k * 7) % 10 < 6:
            message = "Tag %s\n" % name
            annotated.append(
                "tag %s\nfrom %s\ntagger %s <%s> %d +0000\ndata %d\n%s\n"
                % (name, sha, TAGGER_NAME, TAGGER_EMAIL, EPOCH + k * 86400, len(message), message)
            )
        else:
            tag_refs[name] = sha

    # Delete the plain generator's remote and tag refs, then write everything in one go.
    old = repo.refs("refs/remotes") + repo.refs("refs/tags")
    if old:
        repo.git("update-ref", "--stdin", input="".join("delete %s\n" % r for r in old))
    lines = []
    for name in new_names:
        lines.append("create refs/heads/%s %s\n" % (name, heads[name]))
    for name, sha in sorted(remote_tip.items()):
        lines.append("create refs/remotes/%s/%s %s\n" % (ORIGIN, name, sha))
    for name, sha in sorted(second.items()):
        lines.append("create refs/remotes/%s/%s %s\n" % (SECOND, name, sha))
    for name, sha in sorted(tag_refs.items()):
        lines.append("create refs/tags/%s %s\n" % (name, sha))
    repo.git("update-ref", "--stdin", input="".join(lines))
    if annotated:  # one process writes every annotated tag object and its ref
        repo.git("fast-import", "--quiet", input="".join(annotated))

    # Remotes and upstreams, written straight into the configuration (nothing is contacted).
    cfg = ['[remote "%s"]\n\turl = %s\n\tfetch = +refs/heads/*:refs/remotes/%s/*\n' % (ORIGIN, ORIGIN_URL, ORIGIN),
           '[remote "%s"]\n\turl = %s\n\tfetch = +refs/heads/*:refs/remotes/%s/*\n' % (SECOND, SECOND_URL, SECOND)]
    for name in paired:
        cfg.append('[branch "%s"]\n\tremote = %s\n\tmerge = refs/heads/%s\n' % (name, ORIGIN, name))
    git_dir = os.path.join(repo.path, repo.git("rev-parse", "--git-dir"))
    with open(os.path.join(git_dir, "config"), "a") as f:
        f.write("".join(cfg))

    # Stashes, oldest first, so stash@{0} is the newest.
    st = Stasher(repo, stash_dir)
    mid = hist.chain[len(hist.chain) // 2]
    tip = hist.head
    side = sorted(heads)[len(heads) // 3]
    abandoned = st.commit(repo.git("rev-parse", mid + "^{tree}"), [mid], "Abandoned experiment, never on a branch", EPOCH + 40 * 86400)
    when = EPOCH + 100 * 86400
    plan = [
        (hist.chain[len(hist.chain) // 4], "main", "On main: half-done rename", False, False),
        (abandoned, "(no branch)", "WIP on (no branch): experiment on a commit no branch holds", False, False),
        (heads[side], side, "WIP on %s: sketch" % side, True, False),
        (mid, "main", "On main: notes and local settings", False, True),
        (tip, "main", "WIP on main: latest", False, False),
    ][: want["stashes"]]
    for i, (base, label, message, staged, untracked) in enumerate(plan):
        st.stash(base, label, message, when + i * 3600, staged=staged, untracked=untracked)
    for f in os.listdir(stash_dir):
        os.remove(os.path.join(stash_dir, f))
    os.rmdir(stash_dir)

    repo.git("pack-refs", "--all")
    repo.git("commit-graph", "write", "--reachable")
    got = verify(repo, want, expect_head)
    got.update(measure(repo, paired, mix_wanted))
    got["head"] = repo.git("rev-parse", "HEAD")
    return got


def pick_remote_tip(repo, hist, local, cat, rng):
    far = cat.startswith("far_")
    kind = cat[4:] if far else cat
    pool = FAR if far else NEAR

    def dist():
        return pool[rng.next(len(pool))]

    if kind == "equal":
        return local
    if kind == "ahead":  # the remote is behind the local branch: an ancestor
        return hist.ancestor(local, dist())[0]
    if kind == "behind":  # the remote is ahead of the local branch: a descendant
        return hist.descendant(local, dist())
    candidates = hist.unmerged + [hist.order[rng.next(len(hist.order))] for _ in range(6)]
    for _ in range(14):
        cand = candidates[rng.next(len(candidates))]
        a, b = distance(repo, local, cand)
        if a > 0 and b > 0:
            if far:
                # Far apart: walk the remote tip further along its own line when it can be done.
                cand = hist.descendant(cand, dist())
                a, b = distance(repo, local, cand)
                if not (a > 0 and b > 0):
                    continue
            return cand
    return hist.ancestor(local, dist())[0]


def measure(repo, paired, wanted):
    mix = {"equal": 0, "ahead": 0, "behind": 0, "both": 0}
    far = 0
    max_ahead = max_behind = 0
    # One call gives every branch's distance to its upstream: "ahead N, behind M", or nothing if equal.
    for line in repo.lines("for-each-ref", "--format=%(refname:short)|%(upstream:track,nobracket)", "refs/heads"):
        name, _, track = line.partition("|")
        if name not in paired:
            continue
        a = b = 0
        for part in track.split(","):
            word = part.split()
            if len(word) == 2 and word[0] == "ahead":
                a = int(word[1])
            elif len(word) == 2 and word[0] == "behind":
                b = int(word[1])
        mix[category_of(a, b)] += 1
        if max(a, b) >= 100:
            far += 1
        max_ahead, max_behind = max(max_ahead, a), max(max_behind, b)
    out = dict(("mix_" + k, v) for k, v in mix.items())
    out.update(mix_pairs=len(paired), mix_far_100_or_more=far, mix_max_ahead=max_ahead, mix_max_behind=max_behind)
    return out


def main(argv):
    ap = argparse.ArgumentParser(description="Adds the refs of the synthetic-100k-refs data set to a plain synthetic repository.")
    ap.add_argument("dir")
    ap.add_argument("--branches", type=int, default=500)
    ap.add_argument("--remote-branches", type=int, default=500)
    ap.add_argument("--tags", type=int, default=500)
    ap.add_argument("--paired", type=int, default=400)
    ap.add_argument("--second-remote-branches", type=int, default=6)
    ap.add_argument("--stashes", type=int, default=5, choices=range(0, 6))
    ap.add_argument("--expect-head", default=KNOWN_HEAD, help="the head the data set must have (default: the plain synthetic-100k head)")
    ap.add_argument("--verify", action="store_true")
    args = ap.parse_args(argv)
    want = {
        "branches": args.branches,
        "origin_branches": args.remote_branches,
        "second_remote_branches": args.second_remote_branches,
        "tags": args.tags,
        "stashes": args.stashes,
        "paired": args.paired,
    }
    repo = Repo(args.dir)
    try:
        got = verify(repo, want, args.expect_head) if args.verify else generate(repo, want, args.expect_head)
    except Fail as e:
        print("add-refs: %s" % e, file=sys.stderr)
        return 1
    for k, v in got.items():
        print("%s=%s" % (k, v))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
