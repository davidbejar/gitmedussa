# The settings file

What gitMedussa remembers between launches: the open tabs and which one is active, up to 10 recent
repositories, the view choices (diff mode, word diff, ignore whitespace, whole file, Path or Tree,
column widths, panel widths, the collapsed details panel) and the folds of the left panel. The
code is `crates/gitmedussa-core/src/settings/`. The maintainer decided on 2026-12-10: one small
file in the per-user application folder, in our own line-based text format, no new dependency,
never inside a repository.

The details of the format below (key names, escaping, limits) are a working choice of the package
that built it; the maintainer decided only the place, the kind of file and the contents.

## Where

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/gitMedussa` |
| Windows | `%APPDATA%\gitMedussa` |

The file is `settings.txt` in that folder. `GITMEDUSSA_SETTINGS_DIR`, when set, names the folder
instead on every system: tests and the benchmark set it so that they never read or write the
settings of the person running them. If no folder can be told (no `HOME` or `APPDATA`), the
program works with settings in memory only and says so once.

## The format

Plain UTF-8, one item per line, in a stable order, with the version on the first line:

```text
gitmedussa-settings 1
# Written by gitMedussa. Edit it only while gitMedussa is closed.
tab = ~/code/example
tab = ~/code/other
active = 1
recent = ~/code/old
diff.mode = split
diff.word = off
diff.ignore_whitespace = on
diff.whole_file = off
details.layout = tree
uncommitted.layout = tree
columns.labels = 200
panel.left = 260
panel.details_collapsed = on

[folds ~/code/other]
closed = folder feature/ui
open = section tags
```

- `key = value` lines hold the choices. A width key is left out for "the program's own default".
  `details.layout` is the Path or Tree choice of the commit details panel; `uncommitted.layout`
  and `stash.layout` are the same choice of the other two panels of the right side, written only
  when they are `tree` (a file written before they existed reads as `path`, and an older version
  skips them as unknown keys).
- `panel.details_collapsed` is read and written by the file code, but the application does not use
  it: the right panel follows the selection.
- `tab` and `recent` name a repository by the top of its work tree once the tab's load has found
  it (the load learns it at no extra Git run), so a restored tab has the repository's name before
  it loads. Until a tab has loaded, and for a repository with no work tree (a bare one), the
  folder that was opened is written. A file written by an older build may name a subfolder: that
  tab keeps the subfolder's name until it has loaded once, and is written with the top from then
  on. Nothing is read from the disk at start to correct it earlier.
- `[folds <path>]` starts the fold choices of one repository (only what differs from the panel's
  default), named like the tabs (the top of the work tree once known). They are kept for open tabs
  and recents only, so the file stays small. Folds saved by an older build under a subfolder are
  found for that tab, and are written under the top after its load.
- Comments start with `#`. A `\r\n` line end and a leading byte order mark are read.

### Paths and names

Any file name fits on one line. Text stays as it is (spaces, `=`, `#`, `[`, non-ASCII), except:

- `%XX` stands for a byte: `%` itself, control characters (a newline in a macOS file name is
  `%0A`), DEL, and on macOS every byte that is not valid UTF-8.
- `%uXXXX` stands for a UTF-16 unit: U+0080 to U+009F, U+2028, U+2029, and on Windows an unpaired
  surrogate (a Windows file name need not be valid UTF-16).
- A space at the start or end of a path is `%20`, and in a name followed by more text on the line
  every space is `%20`.

A file moved between the two systems reads back as well as the target system can represent it.

### Reading is tolerant

Reading never fails and never panics. No usable first line, an empty file or a file over 1 MiB
gives the defaults. Otherwise each line is read on its own:

- an unknown key or section, and the lines of an unknown section, are skipped;
- a damaged line (no `=`, a broken escape, an unknown word) is skipped, and the rest is kept;
- a value out of range (a width not in `(0, 4096]`, a word that is not a choice) is read as "not
  set", which means the program's default;
- a line that is not valid UTF-8 is skipped;
- a newer format version is read as far as it is understood, and then never written over (see
  below).

Skipped lines are dropped, not preserved: the next save writes only what this version knows.
The exception is a file of a newer format version: the store keeps it as it is for the whole run
(`SettingsStore::newer_version`), so an older program never destroys what a newer one saved. At
most 100 tabs, 10 recents and 200 fold choices per repository are kept.

A read that fails because another program holds the file open for a moment (access denied, or a
sharing violation on Windows; a replacing write can cause it) is tried again up to three times, 20
ms apart: 60 ms at the worst, and only in that rare case. A missing file is reported at once. If
the file stays held, the store starts with the defaults, says the file was unreadable, and does not
write for the whole run, so the file is never replaced by defaults it merely could not open.

### Writing is atomic

The new text is written to a file of its own in the same folder (named after the process and a
counter), flushed to the disk, and renamed over `settings.txt`. A reader sees the old file or the
new one, never half of one. Two running copies end with the last writer's text. The store writes
nothing if nothing changed since it last wrote or read, and only inside its own folder. It
writes after a pause and at quit (the application decides when; the disk work can run off the
main thread). The application waits 0.4 s after a change (a tab event, a change of window focus,
a drag of a panel divider, a change of Path or Tree, a choice in the diff view), writes once for
a burst, and writes the last state at the quit and when the window is closed. The column widths
and the folds have no change event: they are written with the next of those. A benchmark run (`--bench`) reads and
writes nothing. The store logs nothing of the file's content: the file holds the user's folder
paths.
