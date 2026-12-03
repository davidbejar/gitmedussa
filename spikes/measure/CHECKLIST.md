# Hands-on check

The measurement scripts cannot press buttons. This is the part you do by hand: once on the Mac and
once in the Windows virtual machine, for each probe. It takes about 10 minutes per probe and
system. Write what you saw in the tables at the end (works, or a problem with a short note).

Do this when the measurement scripts are NOT running.

## Start the probe

On the Mac, from the repository folder (the first call builds the probe if needed; later calls
open it at once):

```sh
spikes/measure/run-mac.sh gpui
spikes/measure/run-mac.sh slint
```

To open the other snapshot (branches printed one block after the other, up to 157 lanes wide),
add `--topo`, for example `spikes/measure/run-mac.sh slint --topo`.

In the Windows virtual machine, in the folder you copied to `C:\gitmedussa-probe` (Windows
PowerShell, not as administrator):

```powershell
powershell -ExecutionPolicy Bypass -File .\run-windows.ps1 gpui
powershell -ExecutionPolicy Bypass -File .\run-windows.ps1 slint
```

Close the probe window when you finish one probe, then start the other one.

## The steps (do them in this order, in each probe)

1. **Look first.** Wait until the commit graph shows. Is the title bar dark (not white or grey)?
   Look at the text at the screen's own scaling: is it sharp, or fuzzy? Put the probe next to the
   mockup (`docs/design/mockup/Main.dc.html`, open it in a browser) and judge: same feel, same
   colours, same spacing? Note anything that looks wrong or unfinished.
2. **Select and move.** Click a commit row: it highlights and the right panel shows its details.
   Press the Up and Down arrow keys and PageDown: the selection moves and stays in view.
3. **Drag a commit onto another commit.** Press the left mouse button on a row, hold it, move the
   pointer down onto another row. While you hold: does the row under the pointer get a drop
   highlight (a blue tint or outline)? Release the button over it: does a small menu with choices
   (for example "Merge ... into ...") open next to the pointer? Click one entry: does the status line
   at the bottom say what you chose? Then do it again and press **Escape** while still holding the
   button: the drag stops and no menu opens.
4. **Right-click a commit.** A menu opens. Move the pointer onto **Reset to this commit**: a second
   menu with Soft, Mixed and Hard opens beside it. Click **Hard**: the status line says
   "Reset to this commit: Hard" with the commit's short id. (Nothing is really reset; the probe only
   records the choice.) Press Escape or click elsewhere: the menu closes.
5. **Drop a file from the file manager.** Drag any file from Finder (Mac) or Explorer (Windows) over
   the probe window: does something show that the window accepts it? Drop it: does the status line
   show the file's path?
6. **Type in the Filter box** at the top of the left panel. Click it, type `feat`: does the branch
   list under it shrink as you type? Press Backspace several times: does it grow back? Do the
   usual editing keys work (arrow keys, select with Shift, copy and paste)?
7. **Open the diff.** Select a commit and press **D** (or click "Open diff" in the right panel). A
   diff of about 20,000 lines opens. Scroll it with the wheel or trackpad. Scroll sideways (Shift +
   wheel, or a horizontal swipe) over the long lines. Does it stay smooth? Press **Escape**: do you
   return to the graph?
8. **Resize and divide.** Drag the window's edge to make it smaller and larger: does the layout
   follow without glitches? Drag the vertical divider between the graph column and the subject
   column to the left and right: does the column follow the pointer without lagging?
9. **Last look.** Move the pointer over rows and toolbar buttons: do they show a hover state? Is
   anything cut off, overlapping, or missing compared to the mockup?

## Results

Mark each cell **works**, **problem**, or **not tried**, and add a short note for any problem.

### Mac

| # | Check | GPUI | GPUI note | Slint | Slint note |
|---|---|---|---|---|---|
| 1 | Title bar dark; text sharp at this scaling; look next to the mockup | | | | |
| 2 | Click a row; Up, Down, PageDown keep the selection in view | | | | |
| 3 | Drag a row onto a row: drop highlight, drop menu, choice in the status line, Escape cancels | | | | |
| 4 | Right-click: menu, "Reset to this commit" submenu, click Hard, status line | | | | |
| 5 | Drop a file from Finder: path in the status line | | | | |
| 6 | Type in the Filter box: the list narrows; editing keys work | | | | |
| 7 | Diff: open with D, scroll both ways, back with Escape | | | | |
| 8 | Resize the window; drag the graph divider | | | | |
| 9 | Hover states; nothing cut off or missing | | | | |

Overall impression of the look next to the mockup, GPUI (Mac):

Overall impression of the look next to the mockup, Slint (Mac):

### Windows (virtual machine)

| # | Check | GPUI | GPUI note | Slint | Slint note |
|---|---|---|---|---|---|
| 1 | Title bar dark; text sharp at this scaling; look next to the mockup | | | | |
| 2 | Click a row; Up, Down, PageDown keep the selection in view | | | | |
| 3 | Drag a row onto a row: drop highlight, drop menu, choice in the status line, Escape cancels | | | | |
| 4 | Right-click: menu, "Reset to this commit" submenu, click Hard, status line | | | | |
| 5 | Drop a file from Explorer: path in the status line | | | | |
| 6 | Type in the Filter box: the list narrows; editing keys work | | | | |
| 7 | Diff: open with D, scroll both ways, back with Escape | | | | |
| 8 | Resize the window; drag the graph divider | | | | |
| 9 | Hover states; nothing cut off or missing | | | | |

Overall impression of the look next to the mockup, GPUI (Windows):

Overall impression of the look next to the mockup, Slint (Windows):

Also note for Windows: display scaling used (100 %, 150 %, ...), and whether the probe window
opened at all, or showed a blank or black window.
