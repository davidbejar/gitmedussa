#!/usr/bin/env python3
"""The third-party notices file of gitMedussa (ADR-0134): what is compiled into the program of one
target, and the licence and notice texts that travel with it. Only the Python standard library and
cargo are used.

  notices.py --target <triple> --output <file>   make the notices file of that target
  notices.py --check                             all three targets: every shipped crate has its
                                                 licence text, no entry of supplement.json is
                                                 unused, and the page of the crates used only to
                                                 build the program is up to date
  notices.py --write-page                        write that page again

The shipped crates are what `cargo tree` gives for `gitmedussa` on the target without dev
dependencies, build dependencies and procedural macros (they run while building and are not in the
program). The crates used only to build it are those `cargo tree` lists with build dependencies and
procedural macros, less the shipped ones. Cargo takes build dependencies for the machine it runs
on, so for this question its compiler is replaced by a stand-in that names the target as that
machine (`host_shim`); this needs a shell, so `--check` and `--write-page` run on macOS or Linux. The texts are the licence and notice files each crate carries. A crate that carries none
needs an entry in supplement.json for its exact version, with texts kept in texts/. A shipped crate
with neither stops the run, and with it the build of the installer.
"""
import argparse
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
TEXTS = os.path.join(HERE, "texts")
PAGE = os.path.join(ROOT, "docs", "security", "third-party-software.md")

# The targets of .github/workflows/package.yml.
TARGETS = ["aarch64-apple-darwin", "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"]

REPOSITORY = "https://github.com/davidbejar/gitmedussa"
RULE = "=" * 78

# A file of a crate that is about licensing, and, of those, one that can hold a licence text.
ABOUT_LICENSING = re.compile(r"(?i)^(licen[cs]e|copying|unlicense|notice|copyright)")
LICENCE_NAME = re.compile(r"(?i)^(licen[cs]e|copying|unlicense)")
# The words by which a licence text grants something (lower case, single spaces). A file without one
# of them points at a licence, it is not its text.
GRANTS = (
    "permission is hereby granted",  # MIT, Unicode-3.0
    "terms and conditions for use, reproduction",  # Apache-2.0
    "redistribution and use in source and binary forms",  # BSD
    "permission to use, copy, modify",  # 0BSD, ISC
    "permission is granted to anyone to use this software",  # Zlib
    "means each individual or legal entity that creates, contributes to",  # MPL-2.0
    "this is free and unencumbered software",  # Unlicense
    "creative commons legal code",  # CC0-1.0
)


class Missing(Exception):
    """A shipped crate has no licence text."""


def parse_tree(output):
    """The (name, version) pairs of `cargo tree --prefix none --format {p}`."""
    found = set()
    for line in output.splitlines():
        words = line.split()
        if len(words) >= 2:
            found.add((words[0], words[1].lstrip("v")))
    return found


def tree_args(target):
    """What is compiled into the program of `target`."""
    return ["cargo", "tree", "--locked", "-p", "gitmedussa", "--target", target,
            "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}"]


def built_args(target):
    """Everything a build of `target` compiles, when asked on that target."""
    return ["cargo", "tree", "--locked", "-p", "gitmedussa", "--target", target,
            "-e", "normal,build", "--prefix", "none", "--format", "{p}"]


def host_shim(rustc, target):
    """A shell script that answers for `rustc` and says that it runs on `target`. Cargo takes build
    dependencies for the machine its compiler names, and has no setting for that."""
    real, host = shlex.quote(rustc), shlex.quote(target)
    return f'''#!/bin/sh
if [ "$1" = "-vV" ]; then {real} -vV | sed "s/^host: .*/host: "{host}"/"; exit; fi
for a in "$@"; do case "$a" in --target|--target=*) exec {real} "$@";; esac; done
exec {real} "$@" --target {host}
'''


def _read(path):
    with open(path, "rb") as f:
        data = f.read()
    try:
        return data.decode("utf-8-sig")
    except UnicodeDecodeError:
        return data.decode("latin-1")


def _text_of(path):
    """The text of a licence file, or None. A symbolic link can be checked out as a file that holds
    the path it points at (Git on Windows, without symlink support): that path is followed, and
    where it leads nowhere there is no text."""
    text = _read(path)
    for _ in range(3):
        pointer = text.strip()
        if not re.fullmatch(r"(\.\./|\./)[^\s]+|[\w.-]+/[\w./-]+", pointer):
            break
        path = os.path.normpath(os.path.join(os.path.dirname(path), pointer))
        if not os.path.isfile(path):
            return None
        text = _read(path)
    return text if text.strip() else None


def _grants(text):
    flat = " ".join(text.split()).lower()
    return any(grant in flat for grant in GRANTS)


def crate_texts(crate, supplement, texts_dir=TEXTS):
    """[(file name, text)] for one package of `cargo metadata`."""
    folder = os.path.dirname(crate["manifest_path"])
    names = sorted(n for n in os.listdir(folder)
                   if ABOUT_LICENSING.match(n) and not n.endswith(".rs")
                   and os.path.isfile(os.path.join(folder, n)))
    own = crate.get("license_file")
    if own and os.path.basename(own) not in names:
        names.append(own.replace(os.sep, "/"))
    texts = []
    has_licence = False
    for name in names:
        path = os.path.join(folder, name)
        text = _text_of(path) if os.path.isfile(path) else None
        if text is None:
            continue
        texts.append((name, text))
        is_licence = LICENCE_NAME.match(os.path.basename(name)) or name == own
        if is_licence and _grants(text):
            has_licence = True

    entry = supplement.get(f"{crate['name']} {crate['version']}")
    if entry:
        for name in entry["texts"]:
            texts.append((name, _read(os.path.join(texts_dir, name))))
        has_licence = True
    if not has_licence:
        raise Missing(f"{crate['name']} {crate['version']}")
    return texts


def _own(crate):
    """Whether a package of `cargo metadata` is the product itself. Having no source is not enough:
    a copy of someone else's crate kept in the repository has none either."""
    name = crate["name"]
    return crate["source"] is None and (name == "gitmedussa" or name.startswith("gitmedussa-"))


def _source(crate):
    source = crate["source"]
    if source is None:
        return f"{REPOSITORY} (a copy kept in gitMedussa's source)"
    if source.startswith("git+"):
        url, _, commit = source[len("git+"):].partition("#")
        return f"{url.split('?')[0]} at {commit}"
    return f"https://crates.io/crates/{crate['name']}/{crate['version']}"


def collect(crates, supplement, texts_dir=TEXTS):
    """One entry per third-party crate, in order. Every crate without a text is named at once.
    The product's own crates are left out (`_own`)."""
    entries, missing = [], []
    for crate in sorted(crates, key=lambda c: (c["name"], c["version"])):
        if _own(crate):
            continue
        try:
            texts = crate_texts(crate, supplement, texts_dir)
        except Missing as e:
            missing.append(str(e))
            continue
        entries.append({"name": crate["name"], "version": crate["version"],
                        "license": crate["license"] or "see its licence file",
                        "source": _source(crate), "texts": texts})
    if missing:
        raise Missing(
            "no licence text for: " + ", ".join(missing)
            + ". Add its upstream licence to packaging/notices/texts/ and an entry for this "
              "version to packaging/notices/supplement.json.")
    return entries


def extra_texts(extras, shipped_names, texts_dir=TEXTS):
    """[(title, [(file name, text)])] of what is not the licence file of a crate: code from others
    inside a crate (added when that crate is shipped) and the standard library (always)."""
    chosen = []
    for extra in extras:
        if "crates" in extra and not shipped_names.intersection(extra["crates"]):
            continue
        chosen.append((extra["title"],
                       [(n, _read(os.path.join(texts_dir, n))) for n in extra["texts"]]))
    return chosen


def _unix(text):
    return text.replace("\r\n", "\n").replace("\r", "\n").strip("\n")


def render(entries, extras, version, target, own_licence):
    """The notices file. Each different text is printed once, under the crates that carry it."""
    lines = [
        f"gitMedussa {version}: licences and third-party notices",
        f"For the {target} build.",
        "",
        "gitMedussa is free software under the GNU General Public License, version 3",
        f"(GPL-3.0-only). Its source for this version is at {REPOSITORY}",
        f"(tag v{version}). The full text of that licence is at the end of this file.",
        "",
        "The program is built from the third-party software listed below. The source of each one",
        "is published at the address beside it.",
        "",
    ]
    for entry in entries:
        lines.append(f"{entry['name']} {entry['version']} ({entry['license']}) {entry['source']}")

    blocks = {}  # the text with its white space flattened -> [text, users]
    for entry in sorted(entries, key=lambda e: (e["name"], e["version"])):
        user = f"{entry['name']} {entry['version']}"
        for _, text in entry["texts"]:
            block = blocks.setdefault(" ".join(text.split()), [_unix(text), []])
            if user not in block[1]:
                block[1].append(user)
    for text, users in sorted(blocks.values(), key=lambda b: (b[1][0], b[0])):
        lines += ["", RULE, "Used by: " + ", ".join(users), RULE, "", text]

    for title, texts in extras:
        lines += ["", RULE, title, RULE]
        for _, text in texts:
            lines += ["", _unix(text)]

    lines += ["", RULE, "gitMedussa: GNU General Public License, version 3", RULE, "",
              _unix(own_licence), ""]
    return "\n".join(lines)


def only_to_build(built, shipped):
    """The third-party crates that a target's build compiles (`built`) and its program does not
    hold (`shipped`)."""
    names = {crate["name"] for crate in shipped}
    return [c for c in built.values() if c["source"] is not None and c["name"] not in names]


def build_only_page(build_only, lock_names, shipped_names=frozenset()):
    """The documentation page of the crates used only to build the program: names and licences, no
    versions, so that it changes only when the set or a licence changes."""
    licences = {}
    for crate in build_only:
        licences.setdefault(crate["name"], set()).add(crate["license"] or "see its licence file")
    lines = [
        "<!-- Generated by packaging/notices/notices.py --write-page. Do not edit by hand. -->",
        "",
        "# Third-party software",
        "",
        "gitMedussa is built from other people's libraries (Rust crates). This page says where their",
        "licences are.",
        "",
        "## What is in the program",
        "",
        "Every installer puts a file named `THIRD-PARTY-NOTICES.txt` beside the program: on macOS in",
        "`gitMedussa.app/Contents/Resources/`, on Windows in the installation folder. The link",
        "\"Third-party notices\" in the About window opens it. It lists the crates compiled into that",
        "build, with their licence and notice texts, the Rust standard library, code from others that",
        "is inside a crate, and gitMedussa's own licence (GPL-3.0-only). It is made while the",
        "installer is built ([ADR-0134](../decisions/adr/0134-third-party-notices-file.md)).",
        "",
        "## What is used only to build it",
        "",
        "These crates run while gitMedussa is built (build scripts, code generators and what they",
        "need) for at least one of the three targets without being part of that target's program, so",
        "its notices file does not list them. A few are part of the program of another system, and are",
        "in that system's file. Crates used only by the tests are not listed here.",
        "",
        "| Crate | Licence |",
        "|---|---|",
    ]
    for name in sorted(licences):
        lines.append(f"| `{name}` | {', '.join(sorted(licences[name]))} |")
    if "unicode-properties" in lock_names and "unicode-properties" not in shipped_names | set(licences):
        lines += [
            "",
            "## In the lock file, but in no build",
            "",
            "`unicode-properties` (with data under the Unicode-3.0 licence) is listed in `Cargo.lock`",
            "because GPUI's web platform uses it. gitMedussa has no web build, so it is neither in the",
            "program nor used to build it.",
        ]
    return "\n".join(lines) + "\n"


def load_supplement():
    with open(os.path.join(HERE, "supplement.json"), encoding="utf-8") as f:
        return json.load(f)


# ---- cargo -------------------------------------------------------------------------------------

def _run(args, env=None):
    result = subprocess.run(args, cwd=ROOT, env=env, capture_output=True, encoding="utf-8")
    if result.returncode != 0:
        sys.exit(f"notices: {' '.join(args)} failed:\n{result.stderr}")
    return result.stdout


def _packages(target):
    meta = json.loads(_run(["cargo", "metadata", "--locked", "--format-version", "1",
                            "--filter-platform", target]))
    return {(p["name"], p["version"]): p for p in meta["packages"]}


def _built(target):
    """The packages a build of `target` compiles on `target`, as package.yml builds it."""
    with tempfile.TemporaryDirectory() as folder:
        shim = os.path.join(folder, "rustc")
        with open(shim, "w", encoding="utf-8") as f:
            f.write(host_shim(os.environ.get("RUSTC", "rustc"), target))
        os.chmod(shim, 0o755)
        # Cargo keeps what a compiler said about itself; this one must not be remembered.
        tree = _run(built_args(target), env=dict(os.environ, RUSTC=shim, CARGO_CACHE_RUSTC_INFO="0"))
    packages = _packages(target)
    return {key: packages[key] for key in parse_tree(tree)}


def _of_target(target, supplement):
    packages = _packages(target)
    shipped = [packages[key] for key in parse_tree(_run(tree_args(target)))]
    entries = collect(shipped, supplement["crates"])
    return packages, shipped, entries


def generate(target, output):
    supplement = load_supplement()
    packages, shipped, entries = _of_target(target, supplement)
    version = next(p["version"] for p in packages.values()
                   if p["name"] == "gitmedussa" and p["source"] is None)
    extras = extra_texts(supplement["extra"], {c["name"] for c in shipped})
    text = render(entries, extras, version, target, _read(os.path.join(ROOT, "LICENSE")))
    os.makedirs(os.path.dirname(os.path.abspath(output)), exist_ok=True)
    # With a byte order mark, so that TextEdit and an older Notepad read it as UTF-8.
    with open(output, "w", encoding="utf-8-sig", newline="\n") as f:
        f.write(text)
    print(f"{output}: {len(entries)} third-party crates for {target}")


def survey():
    """(the page's text, the entries of the supplement that no target uses)."""
    supplement = load_supplement()
    build_only, shipped_names, shipped_keys = [], set(), set()
    for target in TARGETS:
        packages, shipped, entries = _of_target(target, supplement)
        print(f"{target}: {len(entries)} shipped third-party crates, all with a licence text")
        shipped_names |= {c["name"] for c in shipped}
        shipped_keys |= {f"{c['name']} {c['version']}" for c in shipped}
        build_only += only_to_build(_built(target), shipped)
    with open(os.path.join(ROOT, "Cargo.lock"), encoding="utf-8") as f:
        lock_names = set(re.findall(r'^name = "([^"]+)"', f.read(), re.M))
    unused = sorted(set(supplement["crates"]) - shipped_keys)
    return build_only_page(build_only, lock_names, shipped_names), unused


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target")
    parser.add_argument("--output")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write-page", action="store_true")
    args = parser.parse_args(argv)
    try:
        if args.check or args.write_page:
            page, unused = survey()
            if args.write_page:
                with open(PAGE, "w", encoding="utf-8", newline="\n") as f:
                    f.write(page)
                print(f"wrote {os.path.relpath(PAGE, ROOT)}")
            problems = []
            if unused:
                problems.append("supplement.json has entries no build uses: " + ", ".join(unused))
            current = _read(PAGE) if os.path.isfile(PAGE) else ""
            if _unix(current) != _unix(page):
                problems.append(f"{os.path.relpath(PAGE, ROOT)} is not up to date: run "
                                "python3 packaging/notices/notices.py --write-page")
            if problems:
                sys.exit("notices: " + "\n".join(problems))
        elif args.target and args.output:
            generate(args.target, args.output)
        else:
            parser.error("give --target with --output, or --check, or --write-page")
    except Missing as e:
        sys.exit(f"notices: {e}")


if __name__ == "__main__":
    main()
