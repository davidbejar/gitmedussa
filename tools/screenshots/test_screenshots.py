"""Tests of the picture tooling (shotlib.py and capture.py). Nothing here launches the application
or captures a window: the real run is not tested, its pieces are.

Run with Pillow installed (the capture virtual environment has it):
    python -m unittest discover -s tools/screenshots -p 'test_*.py'
Without Pillow the image tests are skipped and the rest runs.
"""
import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import capture  # noqa: E402
import shotlib  # noqa: E402

try:
    from PIL import Image, ImageDraw
except ImportError:  # pragma: no cover
    Image = None

needs_pillow = unittest.skipUnless(Image is not None, "Pillow is not installed")

BACKGROUND = (22, 24, 29)
TEXT = (154, 163, 178)


def noisy_image(width, height):
    """Many different colours, like a gradient with antialiased text: no 256-colour palette fits."""
    image = Image.new("RGBA", (width, height))
    pixels = image.load()
    for y in range(height):
        for x in range(width):
            pixels[x, y] = ((x * 37 + y * 11) % 256, (x * 7 + y * 53) % 256, (x * 19 + y * 29) % 256, 255)
    return image


def synthetic_window(scale=2.0, width_pt=1280, height_pt=800, path_end_pt=700.0):
    """A made-up window picture: a status bar with a path drawn as blocks of 'letters' up to
    path_end_pt, then a gap of 16 points and a branch name."""
    image = Image.new("RGB", (int(width_pt * scale), int(height_pt * scale)), (30, 33, 40))
    draw = ImageDraw.Draw(image)
    top = int((height_pt - 26) * scale)
    draw.rectangle([0, top, image.width, image.height], fill=BACKGROUND)
    y0, y1 = top + int(8 * scale), top + int(18 * scale)
    x = 12.0
    while x < path_end_pt:
        draw.rectangle([int(x * scale), y0, int((x + 5) * scale), y1], fill=TEXT)
        x += 6.0
    draw.rectangle([int((path_end_pt + 16) * scale), y0, int((path_end_pt + 40) * scale), y1], fill=TEXT)
    return image


@needs_pillow
class Redaction(unittest.TestCase):
    def test_the_rectangle_is_known_for_known_metrics(self):
        # 2x display, window 1280 by 800 points, the folder name starts at 330 points
        rect = shotlib.status_path_rect((2560, 1600), 2.0, 330.0)
        self.assertEqual(rect, (12, 1550, 660, 1600))

    def test_the_rectangle_stays_inside_the_picture_and_covers_the_bottom_edge(self):
        left, top, right, bottom = shotlib.status_path_rect((2560, 1600), 2.0, 5000.0)
        self.assertEqual((right, bottom), (2560, 1600))
        self.assertTrue(0 <= left < right and 0 <= top < bottom)

    def test_one_x_displays_work_too(self):
        self.assertEqual(shotlib.status_path_rect((1280, 800), 1.0, 330.0), (6, 775, 330, 800))

    def test_an_empty_box_is_refused(self):
        with self.assertRaises(shotlib.RedactionError):
            shotlib.status_path_rect((2560, 1600), 2.0, -20.0)

    def test_the_scale_comes_from_the_widths(self):
        self.assertEqual(shotlib.scale_of(2560, 1280.0), 2.0)
        with self.assertRaises(shotlib.RedactionError):
            shotlib.scale_of(0, 1280.0)

    def test_the_start_of_the_path_is_solid_and_the_folder_name_is_untouched(self):
        image = synthetic_window()
        rect = shotlib.redact_status_path(image, 2.0, 330.0)
        self.assertTrue(shotlib.rect_is_solid(image, rect))
        pixels = image.load()
        for x in range(0, rect[2]):
            for y in range(rect[1], rect[3]):
                self.assertNotEqual(pixels[x, y], TEXT, (x, y))
        # the folder name (text right of the box) is still there
        self.assertTrue(any(pixels[x, rect[1] + 30] == TEXT for x in range(rect[2] + 20, int(690 * 2.0))))

    def test_nothing_above_the_status_bar_changes(self):
        image = synthetic_window()
        before = image.crop((0, 0, image.width, 1540)).tobytes()
        shotlib.redact_status_path(image, 2.0, 330.0)
        self.assertEqual(image.crop((0, 0, image.width, 1540)).tobytes(), before)

    def test_without_a_measurement_the_whole_path_is_covered(self):
        image = synthetic_window()
        rect = shotlib.redact_status_path(image, 2.0, None)
        self.assertGreaterEqual(rect[2], 700 * 2)
        self.assertLess(rect[2], 716 * 2)
        pixels = image.load()
        for x in range(0, 700 * 2):
            for y in range(rect[1], rect[3]):
                self.assertNotEqual(pixels[x, y], TEXT)

    def test_a_measurement_that_disagrees_with_the_picture_is_refused(self):
        image = synthetic_window(path_end_pt=700.0)
        self.assertAlmostEqual(shotlib.check_measurement(image, 2.0, 700.0), 700.0, delta=2.0)
        with self.assertRaises(shotlib.RedactionError):
            shotlib.check_measurement(image, 2.0, 640.0)

    def test_the_measurement_must_agree_to_two_points(self):
        image = synthetic_window(path_end_pt=700.0)
        seen = shotlib.ink_extent_of_status_text(image, 2.0) / 2.0
        shotlib.check_measurement(image, 2.0, seen + 1.5)
        shotlib.check_measurement(image, 2.0, seen - 1.5)
        for wrong in (seen + 2.5, seen - 2.5):
            with self.assertRaises(shotlib.RedactionError):
                shotlib.check_measurement(image, 2.0, wrong)
        self.assertEqual(shotlib.REDACTION_MARGIN_PT, 0.0)

    def test_a_still_keeps_its_alpha_channel(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.png")
            image = noisy_image(64, 64)
            image.putpixel((0, 0), (0, 0, 0, 0))
            shotlib.optimise_png(image, path)
            with Image.open(path) as saved:
                self.assertEqual(saved.mode, "RGBA")
                self.assertEqual(saved.getpixel((0, 0))[3], 0)
                self.assertEqual(saved.tobytes(), image.tobytes())  # true-colour: every pixel exactly

    def test_a_flat_picture_may_take_a_palette_and_stays_exact_to_the_tolerance(self):
        with tempfile.TemporaryDirectory() as tmp:
            flat = Image.new("RGBA", (1200, 1200), (30, 33, 40, 255))
            for i in range(40):  # a few hundred flat colours
                flat.paste(((i * 6) % 256, (i * 11) % 256, (i * 3) % 256, 255), (i * 20, 100, i * 20 + 15, 1100))
            a, b = os.path.join(tmp, "palette.png"), os.path.join(tmp, "colour.png")
            palette_size = shotlib.optimise_png(flat, a)
            colour_size = shotlib.optimise_png(flat, b, palette_tolerance=None)
            self.assertLessEqual(palette_size, colour_size)  # never bigger than the lossless one
            with Image.open(a) as saved:
                from PIL import ImageChops

                diff = ImageChops.difference(saved.convert("RGBA"), flat)
                self.assertLessEqual(max(high for _, high in diff.getextrema()), shotlib.PALETTE_TOLERANCE)

    def test_a_picture_the_palette_would_spoil_stays_true_colour(self):
        quantised, error = shotlib.palette_error(noisy_image(128, 128))
        self.assertGreater(error, shotlib.PALETTE_TOLERANCE)
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "n.png")
            shotlib.optimise_png(noisy_image(128, 128), path)
            with Image.open(path) as saved:
                self.assertEqual(saved.mode, "RGBA")

    def test_the_box_is_opaque_on_a_picture_with_alpha(self):
        image = synthetic_window().convert("RGBA")
        rect = shotlib.redact_status_path(image, 2.0, 330.0)
        self.assertEqual(image.getpixel((rect[0], rect[1]))[3], 255)

    def test_a_status_bar_with_no_text_is_an_error(self):
        image = Image.new("RGB", (2560, 1600), BACKGROUND)
        with self.assertRaises(shotlib.RedactionError):
            shotlib.redact_status_path(image, 2.0, None)

    def test_extra_rectangles_are_in_points(self):
        image = Image.new("RGB", (400, 400), (255, 255, 255))
        rects = shotlib.redact_rects(image, [(10, 20, 50, 40)], 2.0)
        self.assertEqual(rects, [(20, 40, 100, 80)])
        self.assertTrue(shotlib.rect_is_solid(image, rects[0]))


def webp_durations(path):
    """The frame durations in an animated WebP file, read from its ANMF chunks (Pillow does not
    report them when reading)."""
    with open(path, "rb") as f:
        data = f.read()
    durations, at = [], 0
    while True:
        at = data.find(b"ANMF", at)
        if at < 0:
            return durations
        durations.append(int.from_bytes(data[at + 20:at + 23], "little"))
        at += 4


@needs_pillow
class Animations(unittest.TestCase):
    def frames(self, count=6):
        return [Image.new("RGB", (640, 400), (i * 30, 40, 80)) for i in range(count)]

    def test_an_animated_webp_keeps_its_frames_and_durations(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.webp")
            size = shotlib.assemble_animation(self.frames(), [66, 66, 500, 66, 66, 900], path, "webp")
            self.assertGreater(size, 0)
            with Image.open(path) as image:
                self.assertEqual(image.n_frames, 6)
                self.assertEqual(image.size, (640, 400))
            self.assertEqual(webp_durations(path), [66, 66, 500, 66, 66, 900])

    def test_the_gif_fallback_keeps_its_frames(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.gif")
            shotlib.assemble_animation(self.frames(), 66, path, "gif")
            with Image.open(path) as image:
                self.assertEqual(image.n_frames, 6)

    def test_frames_are_shrunk_to_the_width(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.webp")
            shotlib.assemble_animation(self.frames(), 66, path, "webp", width=320)
            with Image.open(path) as image:
                self.assertEqual(image.size, (320, 200))

    def test_fit_stays_under_the_size_limit_or_says_it_cannot(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.webp")
            size, width, _ = shotlib.fit_animation(self.frames(), 66, path, 100_000)
            self.assertLessEqual(size, 100_000)
            with self.assertRaises(RuntimeError):
                shotlib.fit_animation(self.frames(), 66, path, 10, widths=(320,), qualities=(50,))

    def test_neighbouring_identical_frames_become_one_that_lasts_longer(self):
        a, b = Image.new("RGB", (8, 8), (0, 0, 0)), Image.new("RGB", (8, 8), (9, 9, 9))
        frames, durations = shotlib.drop_repeats([a, a.copy(), b, b.copy(), b.copy(), a.copy()], [10] * 6)
        self.assertEqual(len(frames), 3)
        self.assertEqual(durations, [20, 30, 10])

    def test_a_still_is_written_as_a_png(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.png")
            shotlib.optimise_png(self.frames(1)[0], path)
            with Image.open(path) as image:
                self.assertEqual(image.format, "PNG")


class Capture(unittest.TestCase):
    def test_the_capture_command_is_one_window_by_its_id(self):
        command = shotlib.capture_command(4321, "/tmp/x.png")
        self.assertEqual(command, ["/usr/sbin/screencapture", "-l", "4321", "-o", "-x", "/tmp/x.png"])
        for forbidden in ("-S", "-R", "-i", "-w", "-v", "-V", "-m"):
            self.assertNotIn(forbidden, command)

    def test_a_window_is_looked_for_by_the_process_that_was_started_here(self):
        import inspect

        self.assertEqual(list(inspect.signature(shotlib.find_window).parameters), ["pid"])


class Plans(unittest.TestCase):
    def test_the_panel_drag_takes_hold_inside_the_divider_handle(self):
        # the handle is 6 points wide and lies inside the left panel: a press on the panel's right edge misses it
        steps = capture.panel_steps({"left_w": 240.0})
        down = [cmd[0] for cmd, _, _ in steps if cmd[0].startswith("mouse down")][0]
        x = float(down.split()[2])
        self.assertTrue(240.0 - 6.0 < x < 240.0, down)

    def test_twenty_six_stills_and_three_animations(self):
        kinds = [s.kind for s in capture.shots()]
        self.assertEqual(kinds.count("still"), 26)
        self.assertEqual(kinds.count("animation"), 3)
        names = [s.name for s in capture.shots()]
        self.assertEqual(len(names), len(set(names)))
        for wanted in ("graph-lanes", "blame-gutter", "left-panel", "command-palette", "welcome", "diff-inline",
                       "tab-bar", "overview-callouts", "compare", "hide-and-solo", "one-column-labels",
                       "row-menu", "row-menu-submenu", "row-menu-no-branch", "details-no-branch"):
            self.assertIn(wanted, names)
        self.assertNotIn("history-blame-anim", names)
        self.assertNotIn("diff-too-large", names)

    def test_the_pictures_of_0_6_0_are_set_up_with_the_commands_of_the_rig(self):
        by_name = {s.name: s for s in capture.shots()}
        # two commits picked for a comparison, and the window must say so before the capture
        compare = by_name["compare"]
        self.assertTrue(any(c.startswith("pick ") and len(c.split()) == 3 for c in compare.setup), compare.setup)
        self.assertEqual(compare.expect.get("picked"), "2")
        # two branches hidden, and the window must say so
        hide = by_name["hide-and-solo"]
        self.assertTrue(any(c.startswith("hide ") and len(c.split()) == 3 for c in hide.setup), hide.setup)
        self.assertEqual(hide.expect.get("hidden"), "2")
        self.assertEqual(sorted(hide.setup[-1].split()[1:]), ["chore/ci-cache", "docs/protocol-v3"])
        # a diff open beside the one-column graph, whose edge is dragged out
        labels = by_name["one-column-labels"]
        # the drag is the rig's one-line `narrow-edge`, which waits for the window to draw (0.6.1: the pointer
        # commands with pauses that stood here were a workaround for the command sending its events at once)
        drag = [c for c in labels.setup if c.startswith(("narrow-edge", "mouse", "wait"))]
        self.assertEqual(drag, ["narrow-edge 300"], labels.setup)
        self.assertEqual(labels.setup[-1], "narrow-edge 300")
        self.assertLess(labels.setup.index("file 0"), labels.setup.index("narrow-edge 300"))
        # the list is scrolled to its very top, so that the Uncommitted changes row shows (0.6.1: it was scrolled out)
        self.assertLess(labels.setup.index("scroll -100000"), labels.setup.index("narrow-edge 300"))
        self.assertEqual(hide.setup[0], "scroll -100000")
        self.assertEqual(labels.expect.get("narrow"), "true")
        self.assertEqual(labels.expect.get("diff"), "true")
        # the details picture shows a commit that carries labels
        self.assertIn("commit {labelled}", by_name["details"].setup)
        # every command of every shot is one the rig knows
        known = {"row", "commit", "wip", "file", "close-diff", "search", "search-clear", "search-step", "left", "right",
                 "tab", "open", "scroll", "scroll-row", "history", "close-history", "finder", "commands", "about",
                 "escape", "key", "type", "mouse", "pick", "hide", "show-all", "narrow-edge", "layout", "measure",
                 "state", "quit", "wait"}
        for shot in capture.shots() + capture.spare_shots():
            for command in shot.setup:
                if command.startswith("@"):
                    self.assertIn(command.split()[0], ("@scroll-to-selected", "@right-click-selected", "@hover-menu-line"), (shot.name, command))
                    continue
                self.assertIn(command.split()[0], known, (shot.name, command))

    def test_the_row_menu_pictures_select_a_commit_scroll_to_it_and_right_click_it(self):
        by_name = {s.name: s for s in capture.shots()}
        for name, pick in (("row-menu", "{two}"), ("row-menu-submenu", "{five}"), ("row-menu-no-branch", "{nobranch}")):
            shot = by_name[name]
            self.assertEqual(shot.setup[0], "commit " + pick, name)
            self.assertLess(shot.setup.index("@scroll-to-selected"), shot.setup.index("@right-click-selected"), name)
            # the window needs a frame between the scroll and the raw pointer events (a real window hit-tests the last frame it drew)
            between = shot.setup[shot.setup.index("@scroll-to-selected"):shot.setup.index("@right-click-selected")]
            self.assertTrue(any(c.startswith("wait ") for c in between), (name, between))
            self.assertEqual(shot.expect.get("menu"), "true", name)
        # only the submenu picture needs the copy with five branches, and it opens a submenu after the menu has drawn
        self.assertEqual(by_name["row-menu-submenu"].variant, "five-branches")
        self.assertIsNone(by_name["row-menu"].variant)
        sub = by_name["row-menu-submenu"].setup
        self.assertTrue(sub.index("@hover-menu-line 1") > sub.index("@right-click-selected"))
        self.assertTrue(any(c.startswith("wait ") for c in sub[sub.index("@right-click-selected"):sub.index("@hover-menu-line 1")]))
        # the submenu opens after the pointer rests more than 200 ms: the last wait is longer than that
        self.assertGreater(float(sub[-1].split()[1]), 0.2)
        # the details of a commit with no branch
        self.assertIn("commit {nobranch}", by_name["details-no-branch"].setup)

    def test_the_finder_picture_shows_a_stash(self):
        finder = [s for s in capture.shots() if s.name == "finder"][0]
        self.assertEqual(capture.FINDER_QUERY, "mesh")  # the stash "WIP: mesh neighbour table" and the branch feature/lora-mesh
        self.assertIn("type " + capture.FINDER_QUERY, finder.setup)

    def test_a_right_click_point_comes_from_the_state_of_the_window(self):
        state = "loaded=true menu=false selected_row=5 row_y=300.0 row_x=148 message_x=612.5 hidden=0"
        self.assertEqual(capture.selected_row_point(state, 800.0), (612.5, 300.0))  # in the message column, not at row_x (a label chip)
        with self.assertRaises(ValueError):
            capture.selected_row_point("selected_row=-1 row_y=-1 row_x=-1 message_x=-1", 800.0)
        with self.assertRaises(ValueError):  # too near the bottom for the menu to open below the pointer
            capture.selected_row_point("selected_row=20 row_y=700 row_x=148 message_x=600", 800.0)
        with self.assertRaises(ValueError):  # scrolled under the header
            capture.selected_row_point("selected_row=2 row_y=90 row_x=148 message_x=600", 800.0)
        self.assertEqual(capture.row_menu_commands(148.0, 300.0),
                         ["mouse move 148.0 300.0", "mouse down 148.0 300.0 right", "mouse up 148.0 300.0 right"])
        x, y = capture.menu_line_point((148.0, 300.0), 1)
        self.assertGreater(x, 148.0)
        self.assertEqual(y, 300.0 + capture.MENU_FIRST_LINE[1] + capture.MENU_LINE_H)

    def test_the_setup_steps_that_need_the_window_send_the_right_commands(self):
        class Rig(object):
            def __init__(self):
                self.sent = []

            def send(self, command, timeout=60):
                self.sent.append(command)
                return "selected_row=7 row_y=260 row_x=150 message_x=560" if command == "state" else "ok"

        rig, context = Rig(), {"window_h": 800.0}
        with mock.patch.object(capture.time, "sleep"):
            capture.run_setup_command(rig, "@scroll-to-selected", {}, context)
            capture.run_setup_command(rig, "@right-click-selected", {}, context)
            capture.run_setup_command(rig, "@hover-menu-line 1", {}, context)
        self.assertIn("scroll-row 4", rig.sent)
        down = rig.sent.index("mouse down 560.0 260.0 right")
        self.assertEqual(rig.sent[down - 1], "mouse move 560.0 260.0")
        self.assertEqual(rig.sent[down + 1], "mouse up 560.0 260.0 right")
        self.assertEqual(context["click"], (560.0, 260.0))
        self.assertTrue(rig.sent[-1].startswith("mouse move "))

    def test_the_filter_box_is_clicked_inside_its_drawn_box(self):
        # lp-filter on the test platform: x 10 to 173, y 110 to 140 (tests/screenshot_scenes.rs checks the layout)
        x, y = capture.FILTER_POINT
        self.assertTrue(10 < x < 173 and 110 < y < 140, (x, y))

    def test_the_spare_stills_are_not_in_the_main_list(self):
        names = set(s.name for s in capture.shots())
        for spare in capture.spare_shots():
            self.assertNotIn(spare.name, names)

    def test_about_is_a_spare_shot_taken_only_when_named(self):
        self.assertNotIn("about", [s.name for s in capture.shots()])
        self.assertIn("about", [s.name for s in capture.spare_shots()])
        self.assertNotIn("about", [s.name for s in capture.chosen_shots(None)])

    def test_about_is_refused_in_the_published_pictures_folder(self):
        for out in ("docs/assets/screens", "/some/where/docs/assets/screens/", "docs/assets/screens/../screens"):
            stderr = io.StringIO()
            with mock.patch.object(subprocess, "Popen", side_effect=AssertionError("launched")), \
                    contextlib.redirect_stderr(stderr):
                code = capture.main(["run", "--repo", "r", "--out", out, "--binary", sys.executable, "--only", "about"])
            self.assertEqual(code, 2, out)
            self.assertIn("about.png", stderr.getvalue())
            self.assertIn("docs/assets/screens", stderr.getvalue())

    def test_about_refusal_resolves_symlinks_relative_paths_and_case(self):
        about = [s for s in capture.spare_shots() if s.name == "about"]
        with tempfile.TemporaryDirectory() as tmp:
            screens = os.path.join(tmp, "docs", "assets", "screens")
            sibling = os.path.join(tmp, "docs", "assets", "other")
            os.makedirs(screens)
            os.makedirs(sibling)
            link = os.path.join(tmp, "shortcut")
            os.symlink(screens, link)
            self.assertIsNotNone(capture.about_refusal(about, link))
            self.assertIsNotNone(capture.about_refusal(about, os.path.join(tmp, "docs", "assets", "Screens")))
            self.assertIsNone(capture.about_refusal(about, sibling))
            before = os.getcwd()
            try:
                os.chdir(screens)
                self.assertIsNotNone(capture.about_refusal(about, "."))
                os.chdir(sibling)
                self.assertIsNotNone(capture.about_refusal(about, "../screens"))
                self.assertIsNone(capture.about_refusal(about, "."))
            finally:
                os.chdir(before)

    def test_about_is_allowed_in_another_folder(self):
        about = [s for s in capture.spare_shots() if s.name == "about"]
        self.assertIsNone(capture.about_refusal(about, "/tmp/elsewhere"))
        self.assertIsNotNone(capture.about_refusal(about, "docs/assets/screens"))
        self.assertIsNone(capture.about_refusal(capture.shots(), "docs/assets/screens"))

    def test_the_scroll_animation_is_guide_only_with_the_required_caption(self):
        scroll = [s for s in capture.shots() if s.name == "scroll"][0]
        self.assertTrue(scroll.guide_only)
        self.assertEqual(scroll.caption.format(count=585),
                         "A scripted scroll through the 585-commit demo repository, captured one frame at a time and "
                         "played back at 15 frames per second. It shows the layout while scrolling, not the application's speed.")
        self.assertEqual([s.name for s in capture.shots() if s.guide_only], ["scroll"])

    def test_an_unknown_picture_name_is_an_error(self):
        with self.assertRaises(ValueError):
            capture.chosen_shots(["overview", "overwiew"])
        self.assertEqual([s.name for s in capture.chosen_shots(["history-diff", "about"])], ["about", "history-diff"])
        with mock.patch.object(subprocess, "Popen", side_effect=AssertionError("launched")), \
                contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(capture.main(["plan", "--only", "nonsense"]), 2)
            self.assertEqual(capture.main(["run", "--repo", "/x", "--out", "/y", "--only", "nonsense"]), 2)

    def test_the_finder_picture_is_saved_only_when_no_repository_row_is_listed(self):
        finder = [s for s in capture.shots() if s.name == "finder"][0]
        self.assertEqual(finder.post_expect.get("finder_repos"), "0")
        self.assertEqual(finder.expect.get("finder_repos"), "0")
        # the query cannot even be fuzzily matched by the names of the three repositories
        query = capture.FINDER_QUERY

        def subsequence(needle, hay):
            it = iter(hay)
            return all(ch in it for ch in needle)

        for name in ("aurora-station", "aurora-dashboard", "aurora-gateway"):
            self.assertFalse(subsequence(query.lower(), name), name)

    def test_the_welcome_screen_opens_no_repository_and_no_tab(self):
        with tempfile.TemporaryDirectory() as work:
            welcome = [s for s in capture.shots() if s.name == "welcome"][0]
            plan = capture.launch_plan(welcome, "/bin/rig", "/demo/aurora-station", ["/demo/a", "/demo/b"], work)
            self.assertEqual(plan["argv"][-1], "1280x800")
            self.assertNotIn("/demo/aurora-station", plan["argv"])
            self.assertEqual(plan["settings_text"].count("tab = "), 0)
            self.assertNotIn("recent", plan["settings_text"])

    def test_the_inline_layout_and_the_crops_are_set(self):
        by_name = {s.name: s for s in capture.shots()}
        self.assertEqual(by_name["diff-inline"].settings["diff.mode"], "inline")
        self.assertIsNotNone(by_name["tab-bar"].crop)
        self.assertEqual(by_name["tab-bar"].tabs, 2)
        self.assertIsNotNone(by_name["blame-gutter"].crop)
        self.assertEqual([n for n, _, _ in by_name["overview-callouts"].callouts], [1, 2, 3, 4, 5, 6])

    def test_every_launch_has_a_settings_folder_of_its_own_inside_the_work_folder(self):
        with tempfile.TemporaryDirectory() as work:
            seen = set()
            for shot in capture.shots():
                plan = capture.launch_plan(shot, "/bin/rig", "/demo/aurora-station", ["/demo/a", "/demo/b"], work)
                folder = plan["env_extra"]["GITMEDUSSA_SETTINGS_DIR"]
                self.assertTrue(folder.startswith(work + os.sep), folder)
                self.assertNotIn(folder, seen)
                seen.add(folder)
                self.assertTrue(plan["settings_text"].startswith("gitmedussa-settings 1\n"))
                self.assertIn("--size", plan["argv"])

    def test_corrections_from_the_command_line_change_crops_and_callouts(self):
        class Args(object):
            crop = ["blame-gutter=1,2,300,400"]
            callout = ["3=50,60"]

        chosen = capture.shots()
        capture.apply_overrides(chosen, Args())
        by_name = {s.name: s for s in chosen}
        self.assertEqual(by_name["blame-gutter"].crop, (1.0, 2.0, 300.0, 400.0))
        self.assertIn((3, 50.0, 60.0), by_name["overview-callouts"].callouts)
        Args.crop = ["nonsense=1,2,3,4"]
        with self.assertRaises(ValueError):
            capture.apply_overrides(chosen, Args())

    def test_the_tabs_picture_opens_three_tabs_and_the_others_one_folder(self):
        with tempfile.TemporaryDirectory() as work:
            by_name = {s.name: s for s in capture.shots()}
            tabs = capture.launch_plan(by_name["overview"], "/bin/rig", "/demo/aurora-station", ["/demo/a", "/demo/b"], work)
            self.assertEqual(tabs["settings_text"].count("tab = "), 3)
            self.assertNotIn("/demo/aurora-station", tabs["argv"])
            hero = capture.launch_plan(by_name["details"], "/bin/rig", "/demo/aurora-station", ["/demo/a", "/demo/b"], work)
            self.assertEqual(hero["settings_text"].count("tab = "), 0)
            self.assertEqual(hero["argv"][-1], "/demo/aurora-station")
            self.assertEqual(hero["argv"][2], "1280x800")
            self.assertEqual(capture.launch_plan(by_name["overview"], "/bin/rig", "/demo/x", ["/a", "/b"], work)["argv"][2], "1300x880")

    @needs_pillow
    def test_the_dry_run_launches_and_captures_nothing(self):
        class Args(object):
            binary = None
            repo = None

        with tempfile.TemporaryDirectory() as out, \
                mock.patch.object(subprocess, "Popen", side_effect=AssertionError("launched")), \
                mock.patch.object(subprocess, "run", side_effect=AssertionError("ran a program")), \
                mock.patch.object(shotlib, "capture_window", side_effect=AssertionError("captured")):
            args = Args()
            args.out = out
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(capture.command_dry_run(args), 0)


class RigProtocol(unittest.TestCase):
    FAKE = (
        "import sys\n"
        "print('READY', flush=True)\n"
        "for line in sys.stdin:\n"
        "    line = line.strip()\n"
        "    if line == 'quit':\n"
        "        print('OK bye', flush=True); break\n"
        "    print(('ERR no' if line.startswith('bad') else 'OK ' + line), flush=True)\n"
    )

    def test_commands_are_answered_and_errors_raise(self):
        with tempfile.TemporaryDirectory() as work:
            plan = {"argv": [sys.executable, "-c", self.FAKE],
                    "env_extra": {"GITMEDUSSA_SETTINGS_DIR": os.path.join(work, "s")},
                    "settings_dir": os.path.join(work, "s"), "settings_text": "gitmedussa-settings 1\n"}
            rig = capture.Rig(plan)
            try:
                rig.wait_ready(10)
                self.assertEqual(rig.send("row 3"), "row 3")
                with self.assertRaises(RuntimeError):
                    rig.send("bad thing")
            finally:
                rig.close()
            self.assertIsNotNone(rig.process.poll())
            with open(os.path.join(work, "s", "settings.txt")) as f:
                self.assertTrue(f.read().startswith("gitmedussa-settings 1"))


class FakeRig(object):
    pid = 4242

    def __init__(self, state="loaded=true finder=true finder_repos=0 tabs=1"):
        self.state = state
        self.sent = []

    def send(self, command, timeout=60):
        self.sent.append(command)
        return self.state


def window_found(window_id=77, rect=(100.0, 100.0, 1280.0, 800.0)):
    return lambda pid: (window_id, rect)


class Guards(unittest.TestCase):
    """The checks that run around each capture, on stubs: no window, no pointer, no capture."""

    def test_the_pointer_rule(self):
        rect = (100.0, 100.0, 1280.0, 800.0)
        self.assertTrue(shotlib.pointer_over(rect, (500.0, 500.0)))
        self.assertTrue(shotlib.pointer_over(rect, (98.0, 500.0)))  # within the margin
        self.assertFalse(shotlib.pointer_over(rect, (20.0, 20.0)))
        self.assertFalse(shotlib.pointer_over(rect, (2000.0, 500.0)))

    def test_it_waits_for_the_pointer_to_leave_then_goes_on(self):
        points = iter([(500.0, 500.0), (500.0, 500.0), (10.0, 10.0)])
        sleeps = []
        clock = iter(range(100))
        shotlib.wait_for_clear_pointer(77, lambda: (77, (100.0, 100.0, 1280.0, 800.0)), lambda: next(points),
                                       sleep=sleeps.append, clock=lambda: next(clock))
        self.assertEqual(len(sleeps), 2)

    def test_a_second_of_clear_time_is_needed_and_a_pointer_inside_restarts_it(self):
        t = [0.0]
        positions = {0.0: "out", 0.1: "out", 0.2: "out", 0.3: "in", 0.4: "out"}

        def clock():
            return t[0]

        def sleep(seconds):
            t[0] = round(t[0] + seconds, 3)

        def pointer():
            where = positions.get(round(t[0], 1), "out")
            return (500.0, 500.0) if where == "in" else (10.0, 10.0)

        shotlib.wait_for_clear_pointer(77, lambda: (77, (100.0, 100.0, 1280.0, 800.0)), pointer, wait=0.1,
                                       sleep=sleep, clock=clock, clear_seconds=1.0)
        # the pointer was inside at 0.3, so the clear second started at 0.4 and ended at 1.4
        self.assertGreaterEqual(t[0], 1.4 - 1e-6)
        self.assertLess(t[0], 1.6)

    def test_the_pointer_is_polled_through_the_settle(self):
        t = [0.0]
        seen = []

        def pointer():
            seen.append(round(t[0], 1))
            return (10.0, 10.0)

        def sleep(seconds):
            t[0] = round(t[0] + seconds, 3)

        shotlib.wait_for_clear_pointer(77, lambda: (77, (100.0, 100.0, 1280.0, 800.0)), pointer, wait=0.1,
                                       sleep=sleep, clock=lambda: t[0], settle=1.0, clear_seconds=0.5)
        self.assertGreaterEqual(t[0], 1.0)
        self.assertGreaterEqual(len(seen), 10)

    def test_it_fails_when_the_pointer_stays_for_the_time_allowed(self):
        clock = iter(range(0, 1000, 10))
        with self.assertRaises(shotlib.PointerError):
            shotlib.wait_for_clear_pointer(77, lambda: (77, (0.0, 0.0, 100.0, 100.0)), lambda: (50.0, 50.0),
                                           timeout=30.0, sleep=lambda s: None, clock=lambda: next(clock))

    def test_a_window_with_another_id_or_none_is_refused(self):
        for found in (None, (78, (0.0, 0.0, 10.0, 10.0))):
            with self.assertRaises(shotlib.PointerError):
                shotlib.wait_for_clear_pointer(77, lambda: found, lambda: (500.0, 500.0), sleep=lambda s: None)

    def test_the_pointer_reader_only_reads(self):
        import inspect

        source = inspect.getsource(shotlib.pointer_position)
        self.assertIn("CGEventGetLocation", source)
        for forbidden in ("CGEventPost", "CGWarpMouse", "CGDisplayMoveCursor", "CGEventCreateMouseEvent"):
            self.assertNotIn(forbidden, source)

    def stubs(self, found=(77, (100.0, 100.0, 1280.0, 800.0)), pointer=(10.0, 10.0), image=None):
        raw = []

        def fake_capture(window_id, path):
            with open(path, "wb") as f:
                f.write(b"raw")
            raw.append(path)
            return image if image is not None else synthetic_window()

        patches = [mock.patch.object(shotlib, "window_bounds", lambda pid: found),
                   mock.patch.object(shotlib, "pointer_position", lambda: pointer),
                   mock.patch.object(shotlib, "capture_window", fake_capture)]
        return patches, raw

    def run_take(self, shot, rig=None, work=None, **stubs):
        patches, raw = self.stubs(**stubs)
        for p in patches:
            p.start()
        try:
            path = os.path.join(work, "raw.png")
            measured = {"status_prefix_end": "330", "status_text_end": "700"}
            return capture.take_picture(shot, rig or FakeRig(), 77, 1280.0, measured, path, pointer_timeout=0.0, clear_seconds=0.0), path
        finally:
            for p in patches:
                p.stop()

    def shot(self, name):
        return [s for s in capture.shots() + capture.spare_shots() if s.name == name][0]

    @needs_pillow
    def test_a_picture_is_redacted_and_the_raw_capture_is_gone(self):
        with tempfile.TemporaryDirectory() as work:
            image, path = self.run_take(self.shot("about"), work=work)
            self.assertFalse(os.path.exists(path))
            rect = shotlib.status_path_rect(image.size, 2.0, 330.0)
            self.assertTrue(shotlib.rect_is_solid(image, rect))

    @needs_pillow
    def test_a_pointer_over_the_window_fails_the_picture(self):
        with tempfile.TemporaryDirectory() as work:
            with self.assertRaises(shotlib.PointerError):
                self.run_take(self.shot("about"), work=work, pointer=(500.0, 500.0))
            self.assertFalse(os.path.exists(os.path.join(work, "raw.png")))

    @needs_pillow
    def test_a_window_with_a_different_id_fails_the_picture(self):
        with tempfile.TemporaryDirectory() as work:
            with self.assertRaises(shotlib.PointerError):
                self.run_take(self.shot("about"), work=work, found=(99, (100.0, 100.0, 1280.0, 800.0)))

    @needs_pillow
    def test_the_finder_picture_is_refused_when_a_repository_row_is_listed(self):
        with tempfile.TemporaryDirectory() as work:
            finder = self.shot("finder")
            image, _ = self.run_take(finder, rig=FakeRig("finder=true finder_repos=0"), work=work)
            self.assertIsNotNone(image)
            with self.assertRaises(capture.PictureRefused):
                self.run_take(finder, rig=FakeRig("finder=true finder_repos=1"), work=work)
            self.assertFalse(os.path.exists(os.path.join(work, "raw.png")))

    @needs_pillow
    def test_a_crop_is_made_after_the_redaction_and_has_the_size_asked_for(self):
        with tempfile.TemporaryDirectory() as work:
            image, _ = self.run_take(self.shot("tab-bar"), work=work)
            self.assertEqual(image.size, (1120, 152))

    @needs_pillow
    def test_the_welcome_screen_without_status_text_needs_no_box_and_with_text_is_covered(self):
        with tempfile.TemporaryDirectory() as work:
            empty = Image.new("RGB", (2560, 1600), BACKGROUND)
            image, _ = self.run_take(self.shot("welcome"), work=work, image=empty, rig=FakeRig("tabs=0"))
            self.assertEqual(image.size, (2560, 1600))
            image, _ = self.run_take(self.shot("welcome"), work=work, image=synthetic_window(), rig=FakeRig("tabs=0"))
            pixels = image.load()
            for x in range(24, 700 * 2):
                self.assertNotEqual(pixels[x, 1580], TEXT)

    @needs_pillow
    def test_callouts_are_drawn_after_the_redaction_and_never_over_it(self):
        image = synthetic_window()
        box = shotlib.redact_status_path(image, 2.0, 330.0)
        boxes = shotlib.annotate(image, [(1, 100.0, 100.0), (2, 1000.0, 787.0)], 2.0, avoid=[box])
        self.assertEqual(len(boxes), 2)
        cx, cy = 200, 200
        self.assertEqual(image.getpixel((cx, cy - 18))[:3], shotlib.CALLOUT_FILL)
        self.assertTrue(shotlib.rect_is_solid(image, box))
        with self.assertRaises(ValueError):
            shotlib.annotate(image, [(3, 100.0, 787.0)], 2.0, avoid=[box])  # over the box
        with self.assertRaises(ValueError):
            shotlib.annotate(image, [(4, 2.0, 2.0)], 2.0)  # leaves the picture

    @needs_pillow
    def test_a_crop_outside_the_picture_is_an_error_and_a_good_one_is_exact(self):
        image = Image.new("RGB", (400, 200), (1, 2, 3))
        self.assertEqual(shotlib.crop_points(image, (10, 20, 60, 70), 2.0).size, (100, 100))
        with self.assertRaises(ValueError):
            shotlib.crop_points(image, (10, 20, 500, 70), 2.0)
        with self.assertRaises(ValueError):
            shotlib.crop_points(image, (10, 20, 10, 70), 2.0)


class WorkFolder(unittest.TestCase):
    def test_the_work_folder_is_removed_even_when_the_run_is_interrupted(self):
        made = []
        real_mkdtemp = tempfile.mkdtemp

        def tracking(*args, **kwargs):
            made.append(real_mkdtemp(*args, **kwargs))
            return made[-1]

        class Args(object):
            only = ["about"]
            crop = None
            callout = None
            menu_at = None
            binary = sys.executable
            out = None
            repo = None

        with tempfile.TemporaryDirectory() as tmp:
            args = Args()
            args.repo = os.path.join(tmp, "aurora-station")
            args.out = os.path.join(tmp, "out")
            os.makedirs(args.repo)
            for name in ("aurora-dashboard", "aurora-gateway"):
                os.makedirs(os.path.join(tmp, name))
            with mock.patch.object(shotlib, "screen_capture_allowed", lambda: True), \
                    mock.patch.object(capture, "resolve_picks", lambda repo: {}), \
                    mock.patch.object(capture.tempfile, "mkdtemp", tracking), \
                    mock.patch.object(capture, "run_shot", side_effect=KeyboardInterrupt()):
                with self.assertRaises(KeyboardInterrupt), contextlib.redirect_stdout(io.StringIO()):
                    capture.command_run(args)
            self.assertEqual(len(made), 1)
            self.assertFalse(os.path.exists(made[0]))


class Picks(unittest.TestCase):
    def test_the_diff_pick_has_a_real_hunk_of_code(self):
        import json

        with tempfile.TemporaryDirectory() as tmp:
            repo = os.path.join(tmp, "aurora-station")
            out = subprocess.run([sys.executable, capture.DEMO_SCRIPT, repo], stdout=subprocess.PIPE, universal_newlines=True, check=True)
            self.assertIn("head", json.loads(out.stdout.strip().splitlines()[-1]))
            sha = capture.find_hunk_commit(repo)
            self.assertIsNotNone(sha)
            files = [l.split("\t") for l in capture.git(repo, "show", "--numstat", "--format=", sha).split("\n") if l.strip()]
            self.assertEqual(len(files), 1)
            added, removed, path = int(files[0][0]), int(files[0][1]), files[0][2]
            self.assertTrue(path.endswith((".c", ".py", ".js")), path)
            self.assertTrue(10 <= added + removed <= 30, (added, removed))
            self.assertTrue(added >= 3 and removed >= 2, (added, removed))
            body = [l[1:] for l in capture.git(repo, "show", "--format=", "-U0", sha).split("\n")
                    if l and l[0] in "+-" and l[:3] not in ("+++", "---")]
            code = [l for l in body if l.strip() and not capture.CONSTANT_LINE.match(l)]
            self.assertTrue(len(code) >= 6, body)
            signed = [l for l in capture.git(repo, "show", "--format=", "-U0", sha).split("\n")
                      if l and l[0] in "+-" and l[:3] not in ("+++", "---")]
            self.assertLessEqual(capture.reindented_share(signed), 0.5)
            self.assertEqual(capture.resolve_picks(repo)["diffc"], sha)

    def test_the_labelled_pick_carries_branch_labels_and_changes_several_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = os.path.join(tmp, "aurora-station")
            subprocess.run([sys.executable, capture.DEMO_SCRIPT, repo], stdout=subprocess.DEVNULL, check=True)
            sha = capture.find_labelled_commit(repo)
            self.assertIsNotNone(sha)
            labels = capture.git(repo, "for-each-ref", "--points-at", sha, "refs/heads", "refs/remotes", "--format=%(refname)").split()
            self.assertTrue(labels, sha)
            files = [l for l in capture.git(repo, "show", "--first-parent", "-m", "--name-only", "--format=", sha).split("\n") if l.strip()]
            self.assertGreaterEqual(len(files), 3)
            self.assertEqual(capture.resolve_picks(repo)["labelled"], sha)

    def test_a_repository_without_a_labelled_commit_gives_none(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertIsNone(capture.find_labelled_commit(tmp))

    def test_a_constants_only_commit_is_not_a_candidate(self):
        with tempfile.TemporaryDirectory() as tmp:
            env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
                       GIT_AUTHOR_NAME="a", GIT_AUTHOR_EMAIL="a@example.org", GIT_COMMITTER_NAME="a", GIT_COMMITTER_EMAIL="a@example.org")

            def run(*args):
                subprocess.run(["git", "-C", tmp] + list(args), env=env, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

            run("init", "-q", "-b", "main")
            lines = ["#define A%d %d" % (i, i) for i in range(12)]
            with open(os.path.join(tmp, "c.c"), "w") as f:
                f.write("\n".join(lines) + "\n")
            run("add", ".")
            run("commit", "-q", "-m", "one")
            with open(os.path.join(tmp, "c.c"), "w") as f:
                f.write("\n".join("#define A%d %d" % (i, i + 5) for i in range(12)) + "\n")
            run("commit", "-q", "-am", "retune")
            self.assertIsNone(capture.find_hunk_commit(tmp))


if __name__ == "__main__":
    unittest.main()


P3_PROFILE = "/System/Library/ColorSync/Profiles/Display P3.icc"


def rounded_window(width=640, height=400, radius=20):
    """A made-up window capture: opaque, with transparent rounded corners, like screencapture's."""
    image = Image.new("RGBA", (width, height), (30, 33, 40, 255))
    mask = Image.new("L", (width, height), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, width - 1, height - 1], radius=radius, fill=255)
    image.putalpha(mask)
    return image


@needs_pillow
class RowMenuPicks(unittest.TestCase):
    """The commits of the row menu pictures, on a small repository made here."""

    @staticmethod
    def repo(tmp):
        folder = os.path.join(tmp, "aurora-station")
        os.makedirs(folder)
        env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1", GIT_AUTHOR_NAME="A", GIT_AUTHOR_EMAIL="a@x.example",
                   GIT_COMMITTER_NAME="A", GIT_COMMITTER_EMAIL="a@x.example")

        def run(*args):
            subprocess.run(["git", "-C", folder] + list(args), env=env, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

        run("init", "-q", "-b", "main")
        ids = []
        for i in range(6):
            run("commit", "-q", "--allow-empty", "-m", "commit %d" % i)
            ids.append(capture.git(folder, "rev-parse", "HEAD").strip())
        run("branch", "feature/a", ids[3])
        run("update-ref", "refs/remotes/origin/feature/a", ids[3])
        run("tag", "v1", ids[1])
        return folder, ids

    def test_a_commit_with_exactly_two_branches_is_found(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, ids = self.repo(tmp)
            self.assertEqual(capture.find_branch_count_commit(folder, 2), ids[3])
            self.assertIsNone(capture.find_branch_count_commit(folder, 5))

    def test_a_commit_that_nothing_points_at_is_found_and_a_tagged_one_is_not(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, ids = self.repo(tmp)
            found = capture.find_unlabelled_commit(folder)
            self.assertIn(found, (ids[4], ids[2], ids[0]))
            self.assertNotIn(found, (ids[5], ids[3], ids[1]))  # HEAD, two branches, a tag
            self.assertEqual(capture.git(folder, "for-each-ref", "--points-at", found).strip(), "")

    def test_the_picks_include_the_two_branch_and_the_no_branch_commits(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, ids = self.repo(tmp)
            picks = capture.resolve_picks(folder)
            self.assertEqual(picks["two"], ids[3])
            self.assertIn("nobranch", picks)

    def test_five_branches_are_added_in_a_copy_and_the_original_stays_as_it_was(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, ids = self.repo(tmp)
            before = capture.git(folder, "for-each-ref")
            copy, extra = capture.make_variant(folder, "five-branches", tmp)
            self.assertEqual(capture.git(folder, "for-each-ref"), before)
            self.assertEqual(os.path.basename(copy), "aurora-station")  # the status bar reads the same folder name
            self.assertNotEqual(os.path.realpath(copy), os.path.realpath(folder))
            self.assertEqual(len(capture.branches_at(copy, extra["five"])), 5)
            self.assertTrue(any(len(r.rsplit("/", 1)[-1]) > 40 or len(r) > 40 for r in capture.EXTRA_BRANCHES))

    def test_a_variant_that_does_not_exist_is_an_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, _ = self.repo(tmp)
            with self.assertRaises(ValueError):
                capture.make_variant(folder, "nope", tmp)

    def test_too_few_names_to_reach_five_is_an_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, ids = self.repo(tmp)
            with self.assertRaises(ValueError):
                capture.add_extra_branches(folder, ids[2], wanted=5, names=("refs/heads/only-one",))


class ColourAndCorners(unittest.TestCase):
    @unittest.skipUnless(os.path.exists(P3_PROFILE), "no Display P3 profile on this machine")
    def test_a_picture_with_a_display_profile_comes_out_srgb_with_no_profile(self):
        from PIL import ImageCms

        profile = ImageCms.ImageCmsProfile(P3_PROFILE)
        image = Image.new("RGBA", (64, 64), (200, 80, 60, 255))
        image.putpixel((0, 0), (0, 0, 0, 0))
        image.info["icc_profile"] = profile.tobytes()
        out = shotlib.to_srgb(image)
        self.assertNotIn("icc_profile", out.info)
        self.assertEqual(out.getpixel((0, 0))[3], 0)  # alpha untouched
        self.assertEqual(out.getpixel((10, 10))[3], 255)
        # P3 red-orange is more saturated than the same numbers in sRGB: the numbers must have changed
        self.assertNotEqual(out.getpixel((10, 10))[:3], (200, 80, 60))
        # visually equal: converting back to P3 gives the colour that went in, within a small tolerance
        back = ImageCms.profileToProfile(out.convert("RGB"), ImageCms.createProfile("sRGB"), profile, outputMode="RGB")
        for want, got in zip((200, 80, 60), back.getpixel((10, 10))):
            self.assertLessEqual(abs(want - got), 2)
        # and the written file carries no profile
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.png")
            shotlib.optimise_png(out, path)
            with open(path, "rb") as f:
                self.assertNotIn(b"iCCP", f.read())

    def test_a_picture_without_a_profile_is_left_as_it_is(self):
        image = noisy_image(32, 32)
        out = shotlib.to_srgb(image)
        self.assertEqual(out.tobytes(), image.tobytes())

    def test_the_box_does_not_square_off_the_rounded_corner(self):
        window = rounded_window(1280 * 2, 800 * 2, radius=48)
        corners = shotlib.window_alpha(window)
        bottom = 800 * 2 - 1
        self.assertEqual(corners.getpixel((14, bottom)), 0)  # inside the box's columns, outside the window shape
        rect = shotlib.status_path_rect(window.size, 2.0, 330.0)
        shotlib.redact(window, rect)  # the box covers that transparent pixel too
        self.assertEqual(window.getpixel((14, bottom))[3], 255)
        shotlib.restore_window_alpha(window, corners)
        self.assertEqual(window.getpixel((14, bottom))[3], 0)  # round again
        self.assertEqual(window.getpixel((rect[0] + 60, bottom)), (0, 0, 0, 255))  # the box itself is whole
        self.assertTrue(shotlib.rect_is_solid(window, (rect[0] + 60, rect[1] + 2, rect[2], rect[3])))

    def test_take_picture_keeps_the_corner_round_and_the_box_black(self):
        guards = Guards("test_the_pointer_rule")
        with tempfile.TemporaryDirectory() as work:
            window = synthetic_window().convert("RGBA")
            mask = Image.new("L", window.size, 0)
            ImageDraw.Draw(mask).rounded_rectangle([0, 0, window.width - 1, window.height - 1], radius=48, fill=255)
            window.putalpha(mask)
            image, _ = guards.run_take(guards.shot("about"), work=work, image=window)
            bottom = image.height - 1
            self.assertEqual(image.getpixel((14, bottom))[3], 0)
            self.assertEqual(image.getpixel((image.width - 14, bottom))[3], 0)
            rect = shotlib.status_path_rect(image.size, 2.0, 330.0)
            self.assertEqual(image.getpixel((rect[0] + 60, bottom)), (0, 0, 0, 255))

    def test_the_animation_corners_stay_transparent_in_webp_and_gif(self):
        frames = [rounded_window(320, 200, 16) for _ in range(3)]
        for i, frame in enumerate(frames):
            ImageDraw.Draw(frame).rectangle([100, 100, 100 + 20 * i, 140], fill=(200, 100, 50, 255))
        with tempfile.TemporaryDirectory() as tmp:
            for kind in ("webp", "gif"):
                path = os.path.join(tmp, "a." + kind)
                shotlib.assemble_animation(frames, 100, path, kind)
                with Image.open(path) as image:
                    self.assertEqual(image.n_frames, 3)
                    for i in range(3):
                        image.seek(i)
                        rgba = image.convert("RGBA")
                        self.assertEqual(rgba.getpixel((0, 0))[3], 0, kind)
                        self.assertEqual(rgba.getpixel((319, 199))[3], 0, kind)
                        self.assertEqual(rgba.getpixel((160, 20))[3], 255, kind)


@needs_pillow
class DerivedStills(unittest.TestCase):
    def test_the_graph_crop_is_cut_from_the_picture_above_the_status_bar(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = os.path.join(tmp, "graph-lanes.png")
            synthetic_window(scale=2.0, width_pt=1280, height_pt=832).save(source)
            target = os.path.join(tmp, "graph-lanes-crop.png")
            capture.derive_still(source, target, capture.GRAPH_LANES_CROP)
            with Image.open(target) as image:
                left, top, right, bottom = capture.GRAPH_LANES_CROP
                self.assertEqual(image.size, (int((right - left) * 2), int((bottom - top) * 2)))
                self.assertTrue(1600 <= image.width <= 2100)  # the README asks for about 1600 to 2000 px at 2x

    def test_a_crop_that_reaches_the_status_bar_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = os.path.join(tmp, "a.png")
            synthetic_window(scale=2.0, width_pt=1280, height_pt=832).save(source)
            with self.assertRaises(ValueError):
                capture.derive_still(source, os.path.join(tmp, "b.png"), (0.0, 100.0, 500.0, 820.0))

    def test_the_derived_list_names_a_taken_picture(self):
        taken = [s.name for s in capture.shots()]
        for name, source, crop in capture.DERIVED_STILLS:
            self.assertIn(source, taken)
            self.assertNotIn(name, taken)
