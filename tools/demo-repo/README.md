# The demo repository

`make-demo-repo.py` builds `aurora-station`, an invented Git repository for the documentation's
pictures of gitMedussa. Nothing in it belongs to a real person or company: it is an imaginary
solar weather station (C firmware, a Python gateway, a JavaScript dashboard, docs), made by eight
invented people with e-mail addresses on the reserved `.example` domain.

## What it contains

| What | Count (profile `station`) |
| --- | --- |
| Commits (all refs) | 585, among them 6 that change 6 to 12 files at once, 24 that rewrite a function (10 to 30 changed lines) and two of about 400 added lines |
| Authors | 8, joining and leaving at different times, in four time zones |
| Local branches | 19, several running in parallel with merges between them |
| Remote-tracking branches | 22, from two remotes (`origin`, `upstream`), some ahead and some behind |
| Tags | 14 (`v0.1.0` to `v2.4.0`, every other one annotated) |
| Stashes | 3, made on three different branches |
| Uncommitted change | 2 modified files (one staged) and 1 new file, on `feature/solar-forecast` |
| One long file | `firmware/src/sampling.c`, renamed once from `sampler.c`, edited by 7 authors in about 90 commits |

The history runs from 2021-03-08 to 2026-12-09. Nothing is dated after the day the tool was
written. The remotes are only refs made locally: the URLs in the configuration point to the
reserved `.example` domain and nothing ever connects to them.

## How to run it

```sh
python3 tools/demo-repo/make-demo-repo.py <parent folder>/aurora-station
```

Name the folder `aurora-station`: gitMedussa's status bar shows the folder's path. The folder must
not exist. It prints one line of JSON: the head commit, the checked-out branch and the counts above.

Two small companions for the "several tabs" picture:

```sh
python3 tools/demo-repo/make-demo-repo.py <parent>/aurora-dashboard --profile dashboard
python3 tools/demo-repo/make-demo-repo.py <parent>/aurora-gateway --profile gateway
```

Needs Python 3.9 or later and `git` 2.32 or later: the script sets `GIT_CONFIG_GLOBAL` so that none of
your Git configuration is read, and Git understands that variable from 2.32 on. Standard library
only. It sends nothing anywhere.

## The commit messages

Subjects are plain sentences built from phrase banks (a sensor, what was done to it), never cut,
some with a scope (`gateway: `) or an issue number, some with a body. The history has the short
kind of work a good team writes: features, fixes, small clean-ups and a few merges and releases.
Release-branch fixes read `Backport to 1.3: ...`.

## It is the same every time

The generator uses its own small random number generator, a fixed start, fixed dates and fixed
author details, and `git fast-import` for the history. Two runs give the same commit ids, branch
tips, tags and stash ids. The test checks it:

```sh
python3 -m unittest discover -s tools/demo-repo -p 'test_*.py'
```

It builds the repository twice (about two seconds each) and compares every ref and every stash id,
and checks the shape (counts of branches, tags, stashes and authors, the renamed long file, no
date in the future, only invented e-mail addresses) and the quality of the messages: no subject cut
with "...", none over 72 characters, none used more than twice, constant-churn subjects under 8%,
a varied top of the graph, and at least five commits with a real code hunk. The test is not run by CI.
