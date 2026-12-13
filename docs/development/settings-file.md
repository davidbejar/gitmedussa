# The settings file

The format of the file where gitMedussa keeps what it remembers between launches, for anyone who wants to read, repair or extend it. The [user guide](../guide/settings.md) says what a user sees; this page is the technical description.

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
  it: the right panel follows the selection. It is the one key of the right panel's collapsed flag.
- `panel.left` and `panel.right` are the widths of the two side panels, and since 0.5.1 they are
  two of the four saved sizes of the layout (one set for all tabs, in logical pixels). A saved
  size has exactly one key: a divider that exists in 0.5.0 keeps its 0.5.0 key (the two panels
  here, the graph's columns as `columns.*`), and only a new divider gets a `layout.*` key. The
  two others are `layout.history_list` and `layout.blame_gutter`; `layout.left_collapsed = on` is
  written only when the left panel is collapsed. A file written by 0.5.0 has none of them and
  reads with the defaults. Version 0.5.0 skips the `layout.*` lines as unknown keys (no notice)
  and drops them at its next save. A size that is not a number, not over zero or over 4096 is
  read as "not set" for that key.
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

Reading never panics. No usable first line, an empty file or a file over 1 MiB gives the defaults
(what then happens to the file is under "A file that cannot be used" below). Otherwise each line
is read on its own:

- an unknown key or section, and the lines of an unknown section, are skipped. A file written by
  a newer version, with keys this version does not know, is therefore read as usual and is never
  treated as damaged;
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
ms apart: 60 ms at the worst, and only in that rare case. A missing file is reported at once.

### A file that cannot be used

A damaged file is never silently replaced by the defaults (maintainer's decision of 2026-12-11).
The store tells why as a typed value (`SettingsStore::file_state`): `Missing`, `Empty`, `Read`, or
`Failed` with `ReadFailure::CannotOpen`, `TooLarge`, `NotText` or `Unparsable`. What happens, by
case:

| The file | Reason | What the program does | Notice |
| --- | --- | --- | --- |
| does not exist, or a part of its path is a file | `Missing` | defaults; the first save makes the file | none (a first start) |
| is empty | `Empty` | defaults; nothing to keep; the first save writes over it | none |
| has a header, with unknown or damaged lines, or of a newer version | `Read` | read as far as understood (see above) | none; a newer version is never written over |
| is bigger than 1 MiB | `TooLarge` | moved aside; defaults | yes, with the backup's name |
| is not valid UTF-8 and has no header (binary, UTF-16) | `NotText` | moved aside; defaults | yes, with the backup's name |
| is text with no `gitmedussa-settings <number>` first line | `Unparsable` | moved aside; defaults | yes, with the backup's name |
| cannot be opened or read (no permission, held beyond the short wait, a folder in its place, a failing disk) | `CannotOpen` | left exactly where it is; nothing is written in this run; defaults in memory | yes: it was left as it is, and settings are not saved in this session |
| was already gone when it was to be moved (another copy of the program, started at the same moment, moved it first) | one of the three above | defaults in memory; nothing is written in this run, so the other copy's new file is never written over (a working choice: allowing saves after looking for a new file would still leave a window for overwriting it) | yes: it had already been moved aside, most likely by another copy, and settings are not saved in this session |
| could not be moved aside (the rename failed) | one of the three above | left where it is; nothing is written in this run | yes: it could not be kept aside, and settings are not saved in this session |

The backup is the file itself, moved (renamed) inside the settings folder, never copied and never
taken out of it. If `settings.txt` is a symbolic link, the link itself is moved (the backup is
then a link too); its target is not followed or touched, and the file the next save makes is a
regular file. The name is `settings.txt.unreadable-<UTC time>`, for example
`settings.txt.unreadable-20261211T101500Z`: no colon, so it is a legal name on Windows too, and the
names sort by time. If that name is taken (even by a dangling link) the program tries `-2`, `-3`
and so on, so an existing backup is never replaced. The backups do not pile up without end: only
the newest five are kept, and making a sixth removes the oldest. Only plain files (not links)
whose name is one the program can make are ever removed: the stamp, then nothing or `-2` to
`-99` without a leading zero (so `-0`, `-1`, `-007` and `-100` are never removed); any other file
in the folder is left alone. The backup just made is never the one removed: if the clock is set
back, so that five older-looking backups are newer by name, the count stays above five until the
clock catches up. The number five and the name are working choices of the package.

The move happens once, at start, before anything can be saved over the file. The next start finds
no file (or the good file the first run saved), so it makes no second backup and shows no notice. A
healthy file is never moved, and a healthy start makes no disk call beyond the one read.

What the user can do with a backup: open it in a text editor and copy back what is worth keeping
(the lines are plain `key = value`), or delete it. To try it again as it is, close gitMedussa and
rename it to `settings.txt`. The program never reads a backup.

The notice is one plain sentence, for example "The settings file could not be read. It was kept as
settings.txt.unreadable-20261211T101500Z and the defaults are used." It names the file, never the
folder, so the home folder and the user name are not shown. It is a strip above the centre of the
window, drawn on the welcome screen too (it belongs to the window, not to a repository). It does
not block anything, and its close button dismisses it for the run. The sentences and the layout
are working choices of the package. The other things the store notes (no folder, a newer version,
damaged lines) are not shown to the user yet.

### Writing is atomic

The new text is written to a file of its own in the same folder (named after the process and a
counter), flushed to the disk, and renamed over `settings.txt`. A reader sees the old file or the
new one, never half of one. Two running copies end with the last writer's text. The store writes
nothing if nothing changed since it last wrote or read, and only inside its own folder. It
writes after a pause and at quit (the application decides when; the disk work can run off the
main thread). The application waits 0.4 s after a change (a tab event, a change of window focus,
a drag of a panel divider, the end of a drag of a graph column edge or its double-click reset, a
change of Path or Tree, a choice in the diff view), writes once for
a burst, and writes the last state at the quit and when the window is closed. The folds have no
change event: they are written with the next of those. A benchmark run (`--bench`) reads and
writes nothing. The store logs nothing of the file's content: the file holds the user's folder
paths.
