"""Safety properties of the GitHub workflows in .github/workflows, read as text (no YAML library,
no network). Run: python3 -m unittest discover -s tools -p 'test_workflows.py'

- No workflow that can be started by hand (workflow_dispatch), nor any workflow it calls, checks
  out a ref taken from an input: a manual run on the default branch would build code named by
  whoever starts it, with the default branch's cache scope (CodeQL rule
  actions/cache-poisoning/poisonable-step).
- The release workflow marks its build as a release, and a release build never uses the cargo
  cache.
"""
import os
import re
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
WORKFLOWS = os.path.join(os.path.dirname(HERE), ".github", "workflows")


def read(name):
    with open(os.path.join(WORKFLOWS, name)) as f:
        return f.read()


def workflow_names():
    return sorted(n for n in os.listdir(WORKFLOWS) if n.endswith((".yml", ".yaml")))


def called(text):
    """The local reusable workflows a workflow calls."""
    return set(re.findall(r"^\s*uses:\s*\./\.github/workflows/([\w.-]+)\s*$", text, re.M))


def dispatchable():
    """Workflows that can be started by hand, and every workflow they call, transitively."""
    found = {n for n in workflow_names() if re.search(r"^\s*workflow_dispatch:", read(n), re.M)}
    todo = list(found)
    while todo:
        for c in called(read(todo.pop())):
            if c not in found:
                found.add(c)
                todo.append(c)
    return found


def step_blocks(text):
    """Each step of each job, as text: from one `- ` item under `steps:` to the next."""
    blocks, current, indent = [], None, None
    for line in text.splitlines():
        m = re.match(r"^(\s*)- ", line)
        if m and (indent is None or len(m.group(1)) == indent):
            if current is not None:
                blocks.append("\n".join(current))
            current, indent = [line], len(m.group(1))
        elif current is not None:
            if line.strip() and len(line) - len(line.lstrip()) <= (indent or 0) and \
                    not line.lstrip().startswith("- "):
                blocks.append("\n".join(current))
                current, indent = None, None
            else:
                current.append(line)
        if re.match(r"^\s*steps:\s*$", line):
            if current is not None:
                blocks.append("\n".join(current))
            current, indent = None, None
    if current is not None:
        blocks.append("\n".join(current))
    return blocks


class Helpers(unittest.TestCase):
    def test_dispatchable_follows_calls(self):
        self.assertIn("package.yml", dispatchable())
        self.assertIn("ci.yml", dispatchable())
        self.assertNotIn("release.yml", dispatchable())

    def test_step_blocks_split_steps(self):
        text = ("jobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n"
                "          ref: x\n      - name: b\n        run: echo\n")
        blocks = step_blocks(text)
        self.assertEqual(len(blocks), 2)
        self.assertIn("ref: x", blocks[0])
        self.assertNotIn("ref: x", blocks[1])


class NoCheckoutOfAnInputByHand(unittest.TestCase):
    def test_no_dispatchable_workflow_checks_out_an_input(self):
        for name in sorted(dispatchable()):
            for block in step_blocks(read(name)):
                if "actions/checkout" not in block:
                    continue
                for ref in re.findall(r"^\s*(?:ref|repository):\s*(.*)$", block, re.M):
                    self.assertNotRegex(
                        ref, r"\binputs\.|github\.event\.inputs\b",
                        "%s checks out a ref taken from an input: %s" % (name, ref))


class ReleaseBuild(unittest.TestCase):
    def test_the_release_workflow_marks_its_build_as_a_release(self):
        text = read("release.yml")
        self.assertIn("package.yml", called(text))
        call = re.search(
            r"uses:[ \t]*\./\.github/workflows/package\.yml[ \t]*\n[ \t]*with:[ \t]*\n((?:[ \t]+\S.*\n)+)",
            text)
        self.assertIsNotNone(call, "release.yml calls package.yml with inputs")
        self.assertRegex(call.group(1), r"^\s*release:\s*true\s*$")

    def test_a_release_build_uses_no_cargo_cache(self):
        caches = [b for b in step_blocks(read("package.yml")) if "rust-cache" in b]
        self.assertEqual(len(caches), 1)
        self.assertRegex(caches[0], r"if:\s*\$\{\{\s*!inputs\.release\s*\}\}")

    def test_the_gate_always_lets_a_release_through(self):
        gate = [b for b in step_blocks(read("package.yml")) if "GITHUB_OUTPUT" in b and "run=" in b]
        self.assertEqual(len(gate), 1)
        self.assertRegex(gate[0], r"RELEASE:\s*\$\{\{\s*inputs\.release\s*\}\}")
        self.assertRegex(gate[0], r'if \[ "\$RELEASE" = true \]; then\s*\n\s*run=true')


if __name__ == "__main__":
    unittest.main()
