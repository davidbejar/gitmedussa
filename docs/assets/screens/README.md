# Pictures of the application

These pictures show gitMedussa open on an invented repository, `aurora-station` (with two companion
repositories, `aurora-dashboard` and `aurora-gateway`, for the tabs). The repository is made by
`tools/demo-repo/make-demo-repo.py`; every author, address, branch and commit in it is invented, and the
addresses end in `.example`.

- The start of the path in the status bar is covered by a black box in every picture, so that the
  path is readable only from the repository's folder onwards.
- The pictures are taken from the real application window by `tools/screenshots/capture.py`, which
  uses the example program `crates/gitmedussa/examples/screenshot-scenes`. Colours are converted to
  sRGB and no colour profile is stored.
- To take them again, follow `tools/screenshots/shots.md`: it says how the demo repository is made, how the
  program is built, what each picture shows and the commands that were used. A picture that
  does not fit its place in a page is retaken, never edited by hand.
- `graph-lanes-crop.png` is not a capture: it is cut from `graph-lanes.png` by `capture.py derive`.
- `scroll.webp` is only for the user guide and always with the text in `scroll.caption.txt`: it is a
  scripted scroll played back at 15 frames per second and shows the layout, not the speed of the
  application.
- The About card is not published: it shows the repository's address, which contains an account name.
