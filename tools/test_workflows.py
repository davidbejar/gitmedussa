"""Safety properties of the GitHub workflows in .github/workflows, read as text (no YAML library,
no network). Run: python3 -m unittest discover -s tools -p 'test_workflows.py'

- A workflow that can be started by hand (workflow_dispatch), and every workflow it calls, checks
  out only an allowed ref: none (the event's commit), `github.sha`, `github.ref` or
  `github.event.pull_request.head.sha`. Any other value of `ref:` or `repository:` on an
  actions/checkout step fails, whatever it comes from (an input, `env.`, a step output), so no
  taint tracking is needed. A manual run on the default branch must not build code that someone
  names, with the default branch's cache scope (CodeQL rule actions/cache-poisoning/poisonable-step).
  Limit: a checkout done by hand inside a `run:` script (`git checkout`, `git fetch`) is not seen
  here; GitHub's CodeQL scan of the pull request is the second net for that.
- The release workflow marks its build as a release; the gate lets a release through; a release
  build uses no cargo cache; and both the release check and the release build fail unless the
  checked-out commit is the run's commit ($GITHUB_SHA).
"""
import os
import re
import shutil
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
WORKFLOWS = os.path.join(os.path.dirname(HERE), ".github", "workflows")

ALLOWED_REFS = {"github.sha", "github.ref", "github.event.pull_request.head.sha"}


def read(folder, name):
    with open(os.path.join(folder, name)) as f:
        return f.read()


def workflow_names(folder):
    return sorted(n for n in os.listdir(folder) if n.endswith((".yml", ".yaml")))


def strip_comments(text):
    return "\n".join(re.sub(r"(^|\s)#.*$", "", line) for line in text.splitlines())


def called(text):
    """The local reusable workflows a workflow calls (quoted or not)."""
    return set(re.findall(
        r"""^\s*(?:-\s*)?uses:\s*["']?\./\.github/workflows/([\w.-]+?)["']?\s*$""",
        strip_comments(text), re.M))


def can_be_started_by_hand(text):
    """workflow_dispatch in any form: a key (quoted or not), `on: workflow_dispatch`, or a list."""
    return re.search(r"""(^|[\s\[,"'])workflow_dispatch(["']?\s*:|[\s\],"']|$)""",
                     strip_comments(text), re.M) is not None


def dispatchable(folder):
    """Workflows that can be started by hand, and every workflow they call, transitively."""
    names = workflow_names(folder)
    found = {n for n in names if can_be_started_by_hand(read(folder, n))}
    todo = list(found)
    while todo:
        for c in called(read(folder, todo.pop())):
            if c in names and c not in found:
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


def unquote(value):
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        value = value[1:-1]
    return value.strip()


def checkout_refs(block):
    """The `ref:` and `repository:` values of a checkout step, block style or flow style."""
    text = strip_comments(block)
    values = re.findall(r"^\s*(?:ref|repository):\s*(.*?)\s*$", text, re.M)
    for flow in re.findall(r"with:\s*\{(.*?)\}\s*$", text, re.M | re.S):
        for item in flow.split(","):
            key, _, value = item.partition(":")
            if unquote(key) in ("ref", "repository"):
                values.append(value)
    return [unquote(v) for v in values]


def allowed(value):
    if value == "":
        return True
    m = re.fullmatch(r"\$\{\{\s*([\w.]+)\s*\}\}", value)
    return m is not None and m.group(1) in ALLOWED_REFS


def violations(folder):
    found = []
    for name in sorted(dispatchable(folder)):
        for block in step_blocks(read(folder, name)):
            if "actions/checkout" not in block:
                continue
            for value in checkout_refs(block):
                if not allowed(value):
                    found.append("%s checks out %s" % (name, value))
    return found


class Fixtures(unittest.TestCase):
    """The checker on small made-up workflows, one shape each."""

    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="workflows-test-")
        self.addCleanup(shutil.rmtree, self.dir, True)

    def write(self, name, text):
        with open(os.path.join(self.dir, name), "w") as f:
            f.write(text)

    def job(self, with_lines):
        return ("jobs:\n  j:\n    runs-on: ubuntu-latest\n    steps:\n"
                "      - uses: actions/checkout@v4\n" + with_lines +
                "      - run: make\n")

    def assertFlagged(self):
        self.assertNotEqual(violations(self.dir), [])

    def assertClean(self):
        self.assertEqual(violations(self.dir), [])

    def test_an_input_ref_is_flagged(self):
        self.write("a.yml", "on:\n  workflow_dispatch:\n" +
                   self.job("        with:\n          ref: ${{ inputs.x }}\n"))
        self.assertFlagged()

    def test_an_env_ref_is_flagged(self):
        self.write("a.yml", "on:\n  workflow_dispatch:\n" +
                   self.job("        with:\n          ref: ${{ env.X }}\n"))
        self.assertFlagged()

    def test_a_step_output_ref_is_flagged(self):
        self.write("a.yml", "on:\n  workflow_dispatch:\n" +
                   self.job("        with:\n          ref: ${{ steps.s.outputs.sha }}\n"))
        self.assertFlagged()

    def test_a_repository_from_an_input_is_flagged(self):
        self.write("a.yml", "on:\n  workflow_dispatch:\n" +
                   self.job("        with:\n          repository: ${{ inputs.repo }}\n"))
        self.assertFlagged()

    def test_a_flow_style_with_is_flagged(self):
        self.write("a.yml", "on:\n  workflow_dispatch:\n" +
                   self.job('        with: { ref: "${{ inputs.x }}", fetch-depth: 0 }\n'))
        self.assertFlagged()

    def test_a_quoted_call_is_followed(self):
        self.write("a.yml", 'on:\n  workflow_dispatch:\njobs:\n  c:\n'
                   '    uses: "./.github/workflows/b.yml"\n')
        self.write("b.yml", "on:\n  workflow_call:\n" +
                   self.job("        with:\n          ref: ${{ inputs.x }}\n"))
        self.assertFlagged()

    def test_a_quoted_trigger_key_counts(self):
        self.write("a.yml", 'on:\n  "workflow_dispatch":\n' +
                   self.job("        with:\n          ref: ${{ inputs.x }}\n"))
        self.assertFlagged()

    def test_a_trigger_list_counts(self):
        self.write("a.yml", "on: [push, workflow_dispatch]\n" +
                   self.job("        with:\n          ref: ${{ inputs.x }}\n"))
        self.assertFlagged()

    def test_a_single_trigger_counts(self):
        self.write("a.yml", "on: workflow_dispatch\n" +
                   self.job("        with:\n          ref: ${{ inputs.x }}\n"))
        self.assertFlagged()

    def test_allowed_refs_pass(self):
        self.write("a.yml", "on:\n  workflow_dispatch:\n" +
                   self.job("        with:\n          ref: ${{ github.sha }}\n") +
                   "  k:\n    runs-on: ubuntu-latest\n    steps:\n"
                   "      - uses: actions/checkout@v4\n        with:\n"
                   "          ref: ${{ github.event.pull_request.head.sha }}\n"
                   "      - uses: actions/checkout@v4\n        with:\n          fetch-depth: 0\n")
        self.assertClean()

    def test_a_workflow_nobody_starts_by_hand_is_not_checked(self):
        self.write("a.yml", "on:\n  push:\n    tags: ['v*']\n" +
                   self.job("        with:\n          ref: ${{ needs.c.outputs.commit }}\n"))
        self.assertClean()

    def test_a_comment_does_not_make_a_workflow_dispatchable(self):
        self.write("a.yml", "# not workflow_dispatch: only a push\non:\n  push:\n" +
                   self.job("        with:\n          ref: ${{ inputs.x }}\n"))
        self.assertClean()


class Helpers(unittest.TestCase):
    def test_dispatchable_follows_calls(self):
        found = dispatchable(WORKFLOWS)
        self.assertIn("package.yml", found)
        self.assertIn("ci.yml", found)
        self.assertNotIn("release.yml", found)

    def test_step_blocks_split_steps(self):
        text = ("jobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n"
                "          ref: x\n      - name: b\n        run: echo\n")
        blocks = step_blocks(text)
        self.assertEqual(len(blocks), 2)
        self.assertIn("ref: x", blocks[0])
        self.assertNotIn("ref: x", blocks[1])


class NoCheckoutOfANamedRefByHand(unittest.TestCase):
    def test_the_repository_workflows_check_out_only_allowed_refs(self):
        self.assertEqual(violations(WORKFLOWS), [])


def names_of(blocks):
    return [(re.search(r"name:\s*(.*)", b) or re.search(r"uses:\s*(\S+)", b)).group(1).strip()
            for b in blocks]


def commit_assertions(blocks):
    """Indexes of steps that fail unless the checkout is the run's commit."""
    return [i for i, b in enumerate(blocks)
            if "git rev-parse HEAD" in b and re.search(r'"\$GITHUB_SHA"', b) and "run:" in b]


class ReleaseBuild(unittest.TestCase):
    def test_the_release_workflow_marks_its_build_as_a_release(self):
        text = read(WORKFLOWS, "release.yml")
        self.assertIn("package.yml", called(text))
        call = re.search(
            r"uses:[ \t]*\./\.github/workflows/package\.yml[ \t]*\n[ \t]*with:[ \t]*\n((?:[ \t]+\S.*\n)+)",
            text)
        self.assertIsNotNone(call, "release.yml calls package.yml with inputs")
        self.assertRegex(call.group(1), r"^\s*release:\s*true\s*$")

    def test_a_release_build_uses_no_cargo_cache(self):
        caches = [b for b in step_blocks(read(WORKFLOWS, "package.yml")) if "rust-cache" in b]
        self.assertEqual(len(caches), 1)
        self.assertRegex(caches[0], r"if:\s*\$\{\{\s*!inputs\.release\s*\}\}")

    def test_the_gate_always_lets_a_release_through(self):
        gate = [b for b in step_blocks(read(WORKFLOWS, "package.yml"))
                if "GITHUB_OUTPUT" in b and "run=" in b]
        self.assertEqual(len(gate), 1)
        self.assertRegex(gate[0], r"RELEASE:\s*\$\{\{\s*inputs\.release\s*\}\}")
        self.assertRegex(gate[0], r'if \[ "\$RELEASE" = true \]; then\s*\n\s*run=true')

    def test_a_release_build_fails_unless_it_built_the_runs_commit(self):
        text = read(WORKFLOWS, "package.yml")
        package_job = text[text.index("\n  package:"):]
        blocks = step_blocks(package_job)
        found = commit_assertions(blocks)
        self.assertEqual(len(found), 1, "one commit assertion in the package job")
        step = blocks[found[0]]
        # Only for a release: pull requests build a merge commit that is not $GITHUB_SHA's head.
        self.assertRegex(step, r"(?m)^\s*if:\s*\$\{\{\s*inputs\.release\s*\}\}\s*$")
        self.assertNotRegex(step.split("run:", 1)[1], r"\$\{\{")
        names = names_of(blocks)
        self.assertLess(found[0], names.index("Build release"), "before the build")
        self.assertGreater(found[0], [i for i, n in enumerate(names) if "actions/checkout" in n][0],
                           "after the checkout")

    def test_the_release_check_fails_unless_it_checked_the_runs_commit(self):
        text = read(WORKFLOWS, "release.yml")
        check_job = text[text.index("\n  check:"):text.index("\n  build:")]
        blocks = step_blocks(check_job)
        found = commit_assertions(blocks)
        self.assertEqual(len(found), 1, "one commit assertion in the check job")
        self.assertNotRegex(blocks[found[0]].split("run:", 1)[1], r"\$\{\{")
        names = names_of(blocks)
        self.assertLess(found[0], names.index("Find the tagged commit"))


class DependencyChecks(unittest.TestCase):
    """deny.yml (ADR-0135): licences and advisories block pull requests, advisories also run every
    week; the tool has one version, and every action is pinned to a commit."""

    def text(self):
        return strip_comments(read(WORKFLOWS, "deny.yml"))

    def test_it_runs_on_pull_requests_into_main_the_iteration_branches_and_weekly(self):
        on = self.text()
        on = on[on.index("\non:"):on.index("\nconcurrency:")]
        self.assertRegex(on, r"pull_request:\s*\n\s*branches:\s*\[main\]")
        self.assertIn('- "iteration/**"', on)
        self.assertIn('- "it[0-9]*/**"', on)
        self.assertRegex(on, r"""schedule:\s*\n\s*-\s*cron:\s*["'][0-9]+ [0-9]+ \* \* [0-6]["']""")
        self.assertNotIn("paths", on)

    def test_the_weekly_run_checks_advisories_and_every_other_run_checks_everything(self):
        text = self.text()
        self.assertIn('if [ "$GITHUB_EVENT_NAME" = schedule ]; then', text)
        self.assertRegex(text, r'"\$deny" --locked check advisories\n\s*else\n\s*"\$deny" --locked check\n')

    def test_the_tool_is_one_version_installed_with_its_lock_file(self):
        text = self.text()
        self.assertRegex(text, r'CARGO_DENY_VERSION: "[0-9]+\.[0-9]+\.[0-9]+"')
        self.assertIn('cargo install cargo-deny --version "$CARGO_DENY_VERSION" --locked', text)

    def test_it_only_reads_and_pins_every_action_to_a_commit(self):
        text = self.text()
        top = re.search(r"(?m)^permissions:\n((?:[ \t]+\S.*\n)+)", text).group(1)
        self.assertEqual(top.strip(), "contents: read")
        self.assertEqual(text.count("permissions:"), 1)
        uses = re.findall(r"^\s*(?:-\s*)?uses:\s*(\S+)", text, re.M)
        self.assertTrue(uses)
        for line in uses:
            self.assertRegex(line, r"@[0-9a-f]{40}$")

    def test_the_notices_are_checked_too(self):
        text = self.text()
        self.assertIn("python3 packaging/notices/notices.py --check", text)
        self.assertIn("python3 -m unittest discover -s packaging/notices -p 'test_*.py'", text)


class DocsWorkflows(unittest.TestCase):
    """pages.yml deploys the documentation site: only on a push to main, with narrow permissions
    and every action pinned to a full commit SHA. docs.yml only reads."""

    SHA_PIN = re.compile(r"^[\w.-]+/[\w.-]+(/[\w./-]+)?@[0-9a-f]{40}(\s+#.*)?$")

    def uses_lines(self, name):
        text = strip_comments(read(WORKFLOWS, name))
        return [m.strip() for m in re.findall(r"^\s*(?:-\s*)?uses:\s*(\S+)", text, re.M)]

    def test_pages_runs_only_on_a_push_to_main(self):
        text = strip_comments(read(WORKFLOWS, "pages.yml"))
        on = text[text.index("on:"):text.index("concurrency:")]
        self.assertRegex(on, r"push:\s*\n\s*branches:\s*\[main\]")
        for other in ("pull_request", "workflow_dispatch", "workflow_call", "schedule", "tags"):
            self.assertNotIn(other, on)
        self.assertNotIn("pages.yml", dispatchable(WORKFLOWS))

    def test_pages_permissions_are_minimal(self):
        text = strip_comments(read(WORKFLOWS, "pages.yml"))
        top = text[text.index("\npermissions:"):text.index("\njobs:")]
        self.assertEqual(re.findall(r"^[ \t]+([\w-]+):[ \t]*(\w+)[ \t]*$", top, re.M), [("contents", "read")])
        deploy = text[text.index("\n  deploy:"):]
        self.assertEqual(sorted(re.findall(r"^[ \t]+([\w-]+):[ \t]*(read|write)[ \t]*$", deploy, re.M)),
                         [("contents", "read"), ("id-token", "write"), ("pages", "write")])
        self.assertIn("name: github-pages", deploy)
        self.assertRegex(text, r"concurrency:\s*\n\s*group:\s*pages")

    def test_docs_workflows_pin_every_action_to_a_commit(self):
        for name in ("docs.yml", "pages.yml"):
            lines = self.uses_lines(name)
            self.assertTrue(lines, name)
            for line in lines:
                full = [l for l in read(WORKFLOWS, name).splitlines() if line in l][0].split("uses:")[1].strip()
                self.assertRegex(full, self.SHA_PIN, "%s: %s" % (name, line))
                self.assertRegex(full, r"#\s*v\d", "%s names its version in a comment" % name)

    def test_docs_workflow_only_reads(self):
        text = strip_comments(read(WORKFLOWS, "docs.yml"))
        self.assertRegex(text, r"permissions:\s*\n\s+contents:\s*read\b")
        self.assertNotRegex(text, r":\s*write\b")
        self.assertIn("mkdocs build --strict", text)

    def test_docs_workflow_checks_the_links_of_the_built_site_after_the_build(self):
        # MkDocs reports a link to a page the site leaves out only as an INFO line, so the strict
        # build passes; tools/check-site-links.py reads the built site and fails on it.
        text = strip_comments(read(WORKFLOWS, "docs.yml"))
        self.assertRegex(text, r"python3 tools/check-site-links\.py --base /gitmedussa/ site\b")
        self.assertLess(text.index("mkdocs build --strict"), text.index("tools/check-site-links.py"))
        self.assertIn("test_check_site_links.py", text)


if __name__ == "__main__":
    unittest.main()
