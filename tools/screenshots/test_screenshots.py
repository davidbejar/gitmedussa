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
        self.assertEqual(rect, (12, 1550, 665, 1600))

    def test_the_rectangle_stays_inside_the_picture_and_covers_the_bottom_edge(self):
        left, top, right, bottom = shotlib.status_path_rect((2560, 1600), 2.0, 5000.0)
        self.assertEqual((right, bottom), (2560, 1600))
        self.assertTrue(0 <= left < right and 0 <= top < bottom)

    def test_one_x_displays_work_too(self):
        self.assertEqual(shotlib.status_path_rect((1280, 800), 1.0, 330.0), (6, 775, 333, 800))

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

    def test_a_still_keeps_its_alpha_channel(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "a.png")
            image = Image.new("RGBA", (40, 40), (0, 0, 0, 0))
            shotlib.optimise_png(image, path)
            with Image.open(path) as saved:
                self.assertEqual(saved.mode, "RGBA")
                self.assertEqual(saved.getpixel((0, 0))[3], 0)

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
    def test_twelve_stills_and_three_animations(self):
        kinds = [s.kind for s in capture.shots()]
        self.assertEqual(kinds.count("still"), 12)
        self.assertEqual(kinds.count("animation"), 3)
        names = [s.name for s in capture.shots()]
        self.assertEqual(len(names), len(set(names)))

    def test_the_spare_stills_are_not_in_the_main_list(self):
        names = set(s.name for s in capture.shots())
        for spare in capture.spare_shots():
            self.assertNotIn(spare.name, names)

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
            self.assertEqual(capture.launch_plan(by_name["overview"], "/bin/rig", "/demo/x", ["/a", "/b"], work)["argv"][2], "1440x900")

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


if __name__ == "__main__":
    unittest.main()
