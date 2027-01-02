"""Checks of tools/ci-local.sh with fake cargo and fake helper scripts: step order, stop at the
first failure, exit codes, the single-step and skip options, the build-slot wrapper, the benchmark
refusal, and the drift check against .github/workflows. They need no build and no slot.
Run: python3 -m unittest discover -s tools -p 'test_ci_local.py'"""
import os
import re
import shutil
import stat
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SCRIPT = os.path.join(HERE, "ci-local.sh")
TARGET = "aarch64-apple-darwin"
SELF_TEST = "python3 -m unittest discover -s tools -p 'test_ci_local.py'"
ALL = ["fmt", "clippy", "test", "orphans", "release", "bench-tools", "notices", "package", "smoke"]


def script_text():
    with open(SCRIPT) as f:
        return f.read()


def write(path, body, mode=0o755):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(body)
    os.chmod(path, mode)


class Fixture(unittest.TestCase):
    """A throwaway git repository that looks enough like the project, and a PATH of fakes."""

    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="ci-local-test-")
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.repo = os.path.join(self.dir, "repo")
        self.bin = os.path.join(self.dir, "bin")
        self.log = os.path.join(self.dir, "log")
        os.makedirs(self.repo)
        subprocess.run(["git", "init", "-q", self.repo], check=True)
        write(os.path.join(self.repo, "Cargo.toml"),
              '[workspace.package]\nversion = "1.2.3"\n', 0o644)
        log = self.log
        write(os.path.join(self.repo, "tools/check-test-orphans.sh"),
              '#!/bin/sh\necho "orphans $*" >> "%s"\n[ "${FAKE_FAIL:-}" = orphans ] && exit 1\nexit 0\n' % log)
        write(os.path.join(self.repo, "packaging/macos/build-dmg.sh"),
              '#!/bin/sh\necho "build-dmg $* mdt=$MACOSX_DEPLOYMENT_TARGET" >> "%s"\n'
              '[ "${FAKE_FAIL:-}" = package ] && exit 1\nexit 0\n' % log)
        write(os.path.join(self.repo, "packaging/macos/smoke-test.sh"),
              '#!/bin/sh\necho "smoke-test $*" >> "%s"\n[ "${FAKE_FAIL:-}" = smoke ] && exit 1\n'
              '[ "${FAKE_NO_FRAME:-}" = 1 ] || echo "OK: a first frame was presented"\nexit 0\n' % log)
        write(os.path.join(self.bin, "cargo"),
              '#!/bin/sh\necho "cargo $*" >> "%s"\n'
              'case "$*" in *"${FAKE_FAIL:-@@none}"*) exit 1;; esac\nexit 0\n' % log)
        write(os.path.join(self.bin, "python3"),
              '#!/bin/sh\necho "python3 $*" >> "%s"\n[ "${FAKE_FAIL:-}" = unittest ] && exit 1\nexit 0\n' % log)
        write(os.path.join(self.bin, "pgrep"),
              '#!/bin/sh\n[ "${FAKE_BENCH:-}" = 1 ] && exit 0\nexit 1\n')
        write(os.path.join(self.bin, "wrapper"),
              '#!/bin/sh\necho "slot $*" >> "%s"\nexec "$@"\n' % log)

    def run_script(self, *args, **env):
        e = {"PATH": self.bin + ":/usr/bin:/bin", "HOME": self.dir}
        e.update(env)
        done = subprocess.run(["bash", SCRIPT, *args], cwd=self.repo, env=e,
                              capture_output=True, text=True, timeout=60)
        return done

    def calls(self):
        if not os.path.exists(self.log):
            return []
        with open(self.log) as f:
            return f.read().splitlines()


class Behaviour(Fixture):
    def test_it_parses(self):
        done = subprocess.run(["bash", "-n", SCRIPT], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_all_steps_run_in_ci_order_and_exit_zero(self):
        done = self.run_script()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        calls = self.calls()
        order = [
            "cargo fmt --all --check",
            "cargo clippy --workspace --all-targets --locked --target %s -- -D warnings" % TARGET,
            "cargo test --workspace --locked --target %s" % TARGET,
            "orphans",
            "cargo build --release --locked --target %s" % TARGET,
            "python3 -m unittest discover -s tools/bench -p test_*.py",
            "python3 packaging/notices/notices.py --target %s --output target/notices/THIRD-PARTY-NOTICES.txt" % TARGET,
            "build-dmg 1.2.3 target/%s/release/gitmedussa out/gitmedussa-1.2.3-macos-arm64.dmg "
            "target/notices/THIRD-PARTY-NOTICES.txt" % TARGET,
            "smoke-test out/gitmedussa-1.2.3-macos-arm64.dmg 1.2.3",
        ]
        self.assertEqual(len(calls), len(order), calls)
        for want, got in zip(order, calls):
            self.assertTrue(got.startswith(want), (want, got))
        self.assertIn("mdt=27.0", calls[7])
        for s in ALL:
            self.assertRegex(done.stdout, r"PASS\s+%s\b" % s)

    def test_it_stops_at_the_first_failure_and_names_the_step(self):
        done = self.run_script(FAKE_FAIL="clippy")
        self.assertEqual(done.returncode, 1)
        self.assertEqual(len(self.calls()), 2, self.calls())
        self.assertRegex(done.stdout + done.stderr, r"FAIL\s+clippy")
        self.assertRegex(done.stdout, r"PASS\s+fmt")

    def test_a_failing_orphan_check_fails_the_run(self):
        done = self.run_script(FAKE_FAIL="orphans")
        self.assertEqual(done.returncode, 1)
        self.assertRegex(done.stdout + done.stderr, r"FAIL\s+orphans")

    def test_only_runs_one_step(self):
        done = self.run_script("--only", "fmt")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.calls(), ["cargo fmt --all --check"])

    def test_package_only_needs_no_earlier_step(self):
        done = self.run_script("--only", "package")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(len(self.calls()), 1)

    def test_an_unknown_step_is_a_usage_error(self):
        done = self.run_script("--only", "nope")
        self.assertEqual(done.returncode, 2)
        self.assertEqual(self.calls(), [])

    def test_skip_smoke_skips_visibly_and_still_passes(self):
        done = self.run_script("--skip-smoke")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertFalse([c for c in self.calls() if c.startswith("smoke-test")])
        self.assertRegex(done.stdout, r"SKIP\s+smoke")

    def test_smoke_fails_when_no_first_frame_was_presented(self):
        done = self.run_script("--only", "smoke", FAKE_NO_FRAME="1")
        self.assertEqual(done.returncode, 1)
        self.assertRegex(done.stdout + done.stderr, r"FAIL\s+smoke")
        self.assertIn("first frame", done.stdout + done.stderr)

    def test_smoke_failure_fails(self):
        done = self.run_script("--only", "smoke", FAKE_FAIL="smoke")
        self.assertEqual(done.returncode, 1)

    def test_summary_shows_durations(self):
        done = self.run_script("--only", "fmt")
        self.assertRegex(done.stdout, r"PASS\s+fmt\s+\d+s")

    def test_cargo_steps_use_the_slot_wrapper_only_when_named(self):
        self.run_script()
        self.assertFalse([c for c in self.calls() if c.startswith("slot")])
        os.remove(self.log)
        wrapper = os.path.join(self.bin, "wrapper")
        done = self.run_script("--skip-smoke", GITMEDUSSA_BUILD_SLOT=wrapper)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        calls = self.calls()
        slots = [i for i, c in enumerate(calls) if c.startswith("slot")]
        self.assertEqual(len(slots), 3, calls)  # clippy, test, release
        for i in slots:
            self.assertTrue(calls[i + 1].startswith("cargo"), calls[i:i + 2])
        self.assertEqual(calls[0], "cargo fmt --all --check")

    def test_a_wrapper_that_is_not_executable_is_refused(self):
        done = self.run_script(GITMEDUSSA_BUILD_SLOT=os.path.join(self.dir, "missing"))
        self.assertEqual(done.returncode, 2)
        self.assertEqual(self.calls(), [])

    def test_it_refuses_to_start_while_a_benchmark_runs(self):
        done = self.run_script(FAKE_BENCH="1")
        self.assertEqual(done.returncode, 2)
        self.assertEqual(self.calls(), [])
        self.assertIn("benchmark", done.stdout + done.stderr)

    def test_it_refuses_outside_a_git_checkout(self):
        done = subprocess.run(["bash", SCRIPT], cwd=self.dir, capture_output=True, text=True,
                              env={"PATH": self.bin + ":/usr/bin:/bin", "HOME": self.dir})
        self.assertEqual(done.returncode, 2)

    def test_the_script_respects_the_machine_rules(self):
        body = script_text()
        self.assertNotIn("osascript", body)
        self.assertNotIn("System Events", body)
        self.assertNotRegex(body, r"CARGO_TARGET_DIR\s*=")
        self.assertNotIn("/Users/", body)
        self.assertIn("/opt/homebrew/opt/rustup/bin", body)

    def test_help_prints_the_header(self):
        done = self.run_script("--help")
        self.assertEqual(done.returncode, 0)
        self.assertIn("--only", done.stdout)
        self.assertIn("--skip-smoke", done.stdout)


def norm(s):
    s = s.replace("${{ matrix.target }}", TARGET)
    s = s.replace("${{ steps.version.outputs.version }}", "$VERSION")
    # The workflows pass the matrix through the environment and quote it; the script does not.
    s = s.replace("$MATRIX_TARGET", TARGET).replace('"', "")
    # package.yml names python by a variable, because the Windows runners call it `python`.
    s = s.replace("$py ", "python3 ")
    return " ".join(s.replace("\\\n", " ").split())


def script_commands():
    cmds = {}
    for m in re.finditer(r"""^CMD_([a-z_]+)=(?:'(.*)'|"(.*)")$""", script_text(), re.M):
        cmds[m.group(1)] = norm(m.group(2) or m.group(3))
    return cmds


def workflow_lines(name):
    with open(os.path.join(ROOT, ".github/workflows", name)) as f:
        return f.read()


def workflow_commands(text, prefixes):
    """Commands of `run:` steps (single line, or a block) that start with one of the prefixes."""
    found = []
    lines = text.splitlines()
    for i, line in enumerate(lines):
        m = re.match(r"\s*(?:- )?run:\s*(.*)$", line)
        if not m:
            continue
        first = m.group(1)
        if first in ("|", ">"):
            indent = len(lines[i + 1]) - len(lines[i + 1].lstrip())
            block, j = [], i + 1
            while j < len(lines) and (not lines[j].strip() or
                                      len(lines[j]) - len(lines[j].lstrip()) >= indent):
                block.append(lines[j].strip())
                j += 1
            body = "\n".join(block)
            body = body.replace("\\\n", " ")
            cmds = [c.strip() for c in body.split("\n") if c.strip()]
        else:
            cmds = [first]
        for c in cmds:
            if c.startswith(prefixes):
                found.append(norm(c))
    return found


class Drift(unittest.TestCase):
    """The commands in the script must be the commands of the macOS arm64 jobs."""

    def test_the_script_lists_every_step(self):
        self.assertEqual(sorted(script_commands()),
                         sorted(s.replace("-", "_") for s in ALL))

    def test_ci_yml_commands_are_the_script_commands(self):
        cmds = script_commands()
        ci = workflow_commands(workflow_lines("ci.yml"),
                               ("cargo ", "tools/", "python3 ", "sh "))
        ci = [c for c in ci if c != "cargo --version"]
        want = [cmds[k] for k in ("fmt", "clippy", "test", "orphans", "release", "bench_tools")]
        want.append(SELF_TEST)  # the bench-tools job runs this script's own test too
        want.append("tools/test-check-test-orphans.sh")  # and the orphan check's shell test
        want.append("python3 -m unittest discover -s tools -p 'test_workflows.py'")  # workflow safety
        self.assertEqual(sorted(ci), sorted(want))

    def test_package_yml_commands_are_the_script_commands(self):
        cmds = script_commands()
        pk = workflow_commands(workflow_lines("package.yml"),
                               ("cargo ", "sh ", '"$py" '))
        want = [cmds[k] for k in ("release", "notices", "package", "smoke")]
        self.assertEqual(sorted(pk), sorted(want))

    def test_the_deployment_target_is_the_workflows(self):
        m = re.search(r'MACOSX_DEPLOYMENT_TARGET:\s*"([\d.]+)"', workflow_lines("package.yml"))
        self.assertIn('MACOSX_DEPLOYMENT_TARGET=%s' % m.group(1), script_text())


if __name__ == "__main__":
    unittest.main()
