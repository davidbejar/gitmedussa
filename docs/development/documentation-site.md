# The documentation site

How the documentation site is built on your machine, how CI checks it and how it reaches GitHub Pages. For anyone who edits the documentation.

## Build it locally

The site uses MkDocs with the Material theme. The tools live in a Python virtual environment, so nothing is installed on the system.

```sh
python3 -m venv .venv-docs
.venv-docs/bin/pip install -r docs/requirements.lock.txt
.venv-docs/bin/mkdocs serve        # preview at http://127.0.0.1:8000
.venv-docs/bin/mkdocs build --strict
```

On Windows the programs are in `.venv-docs\Scripts\`. The built site goes to `site/`, which Git ignores.

## The pinned tools

- `docs/requirements.txt` is the file a person edits. It names the two top-level packages, MkDocs and Material for MkDocs, at exact versions.
- `docs/requirements.lock.txt` is the full `pip freeze` of an environment built from it: every package at an exact version. CI and the Pages workflow install this file, so they get the tested set.

To change a version, edit `docs/requirements.txt`, make a new environment (`python3 -m venv .venv-lock`, `.venv-lock/bin/pip install -r docs/requirements.txt`), run `mkdocs build --strict` with it, then write `.venv-lock/bin/pip freeze > docs/requirements.lock.txt`.

The lock file has no hashes. Installing with `--require-hashes` would be a possible later step.

## No request to another host

A page of the built site must not ask any other host for anything when it is viewed. This is a working choice of the project's orchestrator, kept because it is the conservative one; the maintainer has not decided it. It is built like this:

- `theme.font: false` in `mkdocs.yml`: no web font. The pages use the system fonts.
- Mermaid is vendored in `docs/assets/vendor/` (version, source and SHA-256 are in its README) and loaded with `extra_javascript`. Material's script fetches Mermaid from `unpkg.com` only when no global `mermaid` exists.
- `overrides/partials/source.html` replaces the theme's repository link in the header with a plain link. The theme's version makes the page fetch the repository's star count from `api.github.com`.
- The mockup `.dc.html` files under `docs/design/mockup/` load web fonts, so they are left out of the site (`exclude_docs`). They stay in the repository, and the pages link to them on GitHub.

One conditional request remains. Material's script loads `https://unpkg.com/resize-observer-polyfill` when the browser has no `ResizeObserver`. Every current browser has it, so in practice no one's browser makes this request. Avoiding it would mean patching the theme's script, which is not cheap.

`tools/check-site-hosts.py` reads every built HTML and CSS file and fails when a script, stylesheet, font, image, frame or CSS `url(...)` or `@import` points to another host. Ordinary `<a href>` links are fine. CI runs it after the build.

`tools/check-site-links.py` reads the same built pages and fails when an internal link or resource (`a`, `link`, `img`, `script` and the like) points to a file that is not in the built site. It exists because MkDocs reports a link to a page the site leaves out (the raw benchmark folders are one) only as an INFO line, so `mkdocs build --strict` and `tools/check-doc-links.py` both pass while the published link is dead. The check skips external links, `mailto:` and other schemes, and anchors alone; it drops the query and the fragment, decodes percent-encoding, and counts a folder as present only if it holds an `index.html`. CI runs it with `--base /gitmedussa/`, because the theme's 404 page links from the root of the published address. To run it by hand: `python3 tools/check-site-links.py --base /gitmedussa/ site`.

Limits: a name must match in case, on every system, because the published site is case-sensitive. The check does not handle a `data:` address inside a `srcset` (it splits at the comma, so the tail can be reported wrongly; no page has one), and it does not read a CSS `url(...)`.

## How CI checks it

The workflow `.github/workflows/docs.yml` runs on pull requests to `main` and on pushes to `iteration/**`, `it[0-9]*/**`, `docs/**` and `docs-push/**` branches. It runs:

1. `mkdocs build --strict`: any missing page, broken link or broken anchor inside the site fails the build.
2. `python3 tools/check-site-hosts.py site`: the check above.
3. `python3 tools/check-site-links.py --base /gitmedussa/ site`: no link of the built pages points to a file the site does not have.
4. `python3 tools/check-doc-links.py`: checks the relative links and anchors of the Markdown files outside `docs/`, and the links from `docs/` to files outside it.
5. The tests of the three checks.

It is a separate workflow so that it does not slow the Rust jobs in `ci.yml`.

## Material for MkDocs: end of life

The build prints this notice:

> Material for MkDocs reaches end of life on May 5, 2027. Critical fixes and security updates continue until that date. Zensical is its maintained successor, built by the same team. Try it alongside MkDocs with your existing mkdocs.yml: https://zensical.org/docs/compatibility/mkdocs/migration/

The maintainer has not yet decided what follows: stay pinned and revisit, move to Zensical, or use another theme.

The notice ends with "To disable this warning, set NO_MKDOCS_2_WARNING=1." CI keeps `NO_MKDOCS_2_WARNING=1` set, so the notice does not fill the build log. The decision above is still open.

## How it is published

The workflow `.github/workflows/pages.yml` runs on every push to `main`, and only then. It builds the site and deploys it with the official GitHub Pages actions. The address is <https://davidbejar.github.io/gitmedussa/>.

## The one setting to switch on

The first deployment fails until the repository owner turns on Pages for GitHub Actions: Settings, Pages, Source: GitHub Actions. This is a repository setting. No workflow changes it.
