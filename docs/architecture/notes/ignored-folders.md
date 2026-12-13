# The ignored-folder list and the watcher

How the watcher learns that the list of ignored folders must be read again, what that costs, and the two choices the maintainer confirmed on 2026-12-10. An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0084](../../decisions/adr/0084-read-the-ignored-folder-list-when-ignore-rules-change.md). Moved whole from item 16 of "Decisions of 2026-12-08 (iteration 3)" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

Built in the fix round after iteration 3, for item 5 of the answers of 2026-12-09 (package
`it3f/ignored-gaps`). The watcher hears only the path of a folder that is made, renamed or
moved, never what moved with it. So when that path is a listed folder, or a folder that holds
one, the watcher now adds the ignore-rules class to the work files, and the refresh reads the
list again. What raises it: on Windows a record that says the path was added or renamed
(old or new name); on macOS an event flagged created or renamed. The cost: one folder read
(usually two `git` processes; one when the case guard fires, three for a rare
`core.ignoreCase` form) on top of the status read, one more status read when the new list
lost a folder, and at most one folder read per signal however many such events it groups.
Gap 1 (a renamed folder that held a `.gitignore` and a listed folder below it) and gap 2 (a
listed folder made again, renamed, or replaced by a file) are closed, and with gap 2 the
Windows gap: a file that replaced a listed folder leaves the new list, so its edits are heard
again. Still without a folder read: any change inside a listed folder, a change of a listed
folder's metadata, and on Windows a record that only says such a folder was modified. Gap 3
stays a known limit: an excludes file (`core.excludesFile`) inside the work tree is an
ordinary work file to the watcher, so editing it does not read the list again; the
window-return catch-up and a manual Refresh do.

Two choices of the package's author, confirmed by the maintainer on 2026-12-10 in the question
dialog with the answer "Both stand (Recommended)":

- (a) A deletion alone, of a listed folder or of a folder that holds one, does not read the
  list again, although the package brief listed "deleted" among the changes that should.
  Nothing is left at that path to change, and whatever is made there later does read the
  list again. Reading it on the deletion would drop `target` from the list right after
  `cargo clean` (or `node_modules` after removing it), so the rebuild that follows would
  cost a status read for each signal until the next read of the list. The cost of the
  choice: the list keeps an entry for a path that is gone, which drops nothing. On macOS a
  folder deleted a few seconds after it was made may still cost one folder read, because
  FSEvents repeats the creation flag (measured: made 5 s before the deletion, reported made
  and removed; made 20 s before, removed only).
- (b) A folder moved to a new place that Git ignores as a whole is not added to the list
  until the next read of the list. This costs extra status reads for changes inside it,
  never a hidden change. It happens when the place it left held no listed folder (a folder
  renamed to a name a rule ignores), and on Windows also when a listed folder, or a folder
  that holds one, is moved into another folder inside the work tree (`target` to
  `old/target`): `ReadDirectoryChangesW` is expected to report such a move as removed and
  added, not as a rename, so neither record raises the class. That Windows behaviour is
  expected from the documented records, not verified on a Windows machine. macOS reports
  both paths of the move as renamed, which raises the class.
