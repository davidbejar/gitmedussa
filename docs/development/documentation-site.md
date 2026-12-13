# The documentation site

How the documentation site is built on your machine, how CI checks it and how it reaches GitHub Pages. For anyone who edits the documentation.

## Build it locally

The site uses MkDocs with the Material theme. The tools live in a Python virtual environment, so nothing is installed on the system.

```sh
python3 -m venv .venv-docs
.venv-docs/bin/pip install -r docs/requirements.txt
.venv-docs/bin/mkdocs serve        # preview at http://127.0.0.1:8000
.venv-docs/bin/mkdocs build --strict
```

On Windows the programs are in `.venv-docs\Scripts\`. The built site goes to `site/`, which Git ignores.

`docs/requirements.txt` names the two top-level packages at exact versions. `docs/requirements.lock.txt` is the full `pip freeze` of the environment they were tested in. CI installs the first file.

## How CI checks it

The workflow `.github/workflows/docs.yml` runs on pull requests to `main` and on pushes to `docs/**` and `docs-push/**` branches. It runs:

1. `mkdocs build --strict`: any missing page, broken link or broken anchor inside the site fails the build.
2. `python3 tools/check-doc-links.py`: checks the relative links and anchors of the Markdown files outside `docs/`, and the links from `docs/` to files outside it.

It is a separate workflow so that it does not slow the Rust jobs in `ci.yml`.

## How it is published

The workflow `.github/workflows/pages.yml` runs on every push to `main`, and only then. It builds the site and deploys it with the official GitHub Pages actions. The address is <https://davidbejar.github.io/gitmedussa/>.

## The one setting to switch on

The first deployment fails until the repository owner turns on Pages for GitHub Actions: Settings, Pages, Source: GitHub Actions. This is a repository setting. No workflow changes it.
