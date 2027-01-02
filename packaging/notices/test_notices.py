"""Tests of packaging/notices/notices.py, the generator of the third-party notices file, and of the
places that put the file into the installers. No cargo and no network: the crates are folders made
here. Run: python3 -m unittest discover -s packaging/notices -p 'test_*.py'
"""
import os
import subprocess
import tempfile
import unittest

import notices

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))

MIT = "MIT License\n\nCopyright (c) A\n\nPermission is hereby granted, free of charge, to any person " \
      "obtaining a copy of this software, to deal in the Software without restriction.\n"
APACHE = "Apache License\nVersion 2.0, January 2004\n\nTERMS AND CONDITIONS FOR USE, REPRODUCTION, " \
         "AND DISTRIBUTION\n\n1. Definitions. \"License\" shall mean the terms and conditions.\n"


class Folder(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = tmp.name

    def write(self, rel, text):
        path = os.path.join(self.tmp, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def crate(self, name, version="1.0.0", files=None, license="MIT", license_file=None, source="registry"):
        for rel, text in (files or {}).items():
            self.write(f"{name}-{version}/{rel}", text)
        os.makedirs(os.path.join(self.tmp, f"{name}-{version}"), exist_ok=True)
        sources = {"registry": "registry+https://github.com/rust-lang/crates.io-index",
                   "git": "git+https://example.invalid/repo?rev=abc#abcdef"}
        return {"name": name, "version": version, "license": license, "license_file": license_file,
                "manifest_path": os.path.join(self.tmp, f"{name}-{version}", "Cargo.toml"),
                "source": sources[source]}


class Tree(unittest.TestCase):
    def test_the_lines_of_cargo_tree_become_a_set_of_name_and_version(self):
        out = "a v1.0.0\nb v0.2.0 (https://example.invalid#abc)\na v1.0.0 (*)\n\n"
        self.assertEqual(notices.parse_tree(out), {("a", "1.0.0"), ("b", "0.2.0")})

    def test_the_shipped_set_leaves_out_build_and_dev_dependencies_and_proc_macros(self):
        args = notices.tree_args("x86_64-pc-windows-msvc")
        self.assertEqual(args[args.index("-e") + 1], "normal,no-proc-macro")
        self.assertEqual(args[args.index("--target") + 1], "x86_64-pc-windows-msvc")
        self.assertEqual(args[args.index("-p") + 1], "gitmedussa")
        self.assertIn("--locked", args)


    def test_the_targets_are_the_three_of_the_package_workflow(self):
        with open(os.path.join(ROOT, ".github", "workflows", "package.yml"), encoding="utf-8") as f:
            workflow = f.read()
        self.assertEqual(len(notices.TARGETS), 3)
        for target in notices.TARGETS:
            self.assertIn(f"target: {target}", workflow)


@unittest.skipUnless(os.name == "posix", "the stand-in compiler is a shell script")
class Built(Folder):
    """What a build of one target compiles, for the page of build-only crates. `cargo tree` takes
    build dependencies for the machine it runs on. A stand-in for the compiler that names the target
    as that machine gives the same answer everywhere: the one of the machine that builds it."""

    def run_stand_in(self, *args):
        real = self.write("rustc", '#!/bin/sh\nif [ "$1" = "-vV" ]; then printf "release: 1.0\\nhost: here\\n"; '
                                   'else echo "$@"; fi\n')
        shim = self.write("shim", notices.host_shim(real, "there-pc-windows-msvc"))
        os.chmod(real, 0o755)
        os.chmod(shim, 0o755)
        return subprocess.run([shim, *args], capture_output=True, text=True, check=True).stdout.split("\n")

    def test_it_names_the_target_as_the_host(self):
        self.assertEqual(self.run_stand_in("-vV")[:2], ["release: 1.0", "host: there-pc-windows-msvc"])

    def test_a_question_without_a_target_is_asked_for_that_target(self):
        self.assertEqual(self.run_stand_in("--print", "cfg")[0], "--print cfg --target there-pc-windows-msvc")

    def test_a_question_with_a_target_is_passed_on_as_it_is(self):
        self.assertEqual(self.run_stand_in("--target", "other", "--print=cfg")[0], "--target other --print=cfg")

    def test_the_built_set_takes_build_dependencies_and_proc_macros_and_no_dev_ones(self):
        args = notices.built_args("aarch64-apple-darwin")
        self.assertEqual(args[args.index("--target") + 1], "aarch64-apple-darwin")
        self.assertEqual(args[args.index("-e") + 1], "normal,build")


class LicenceTexts(Folder):
    def test_every_licence_and_notice_file_of_the_crate_is_taken(self):
        crate = self.crate("a", files={"LICENSE-MIT": MIT, "LICENSE-APACHE": APACHE,
                                       "NOTICE": "a notice of a\n", "README.md": "no\n"})
        texts = notices.crate_texts(crate, {})
        self.assertEqual([name for name, _ in texts], ["LICENSE-APACHE", "LICENSE-MIT", "NOTICE"])
        self.assertEqual(texts[1][1], MIT)

    def test_the_license_file_of_the_manifest_is_taken(self):
        crate = self.crate("a", files={"legal/terms.txt": MIT}, license=None, license_file="legal/terms.txt")
        self.assertEqual([n for n, _ in notices.crate_texts(crate, {})], ["legal/terms.txt"])

    def test_a_crate_without_a_licence_file_and_without_a_supplement_is_missing(self):
        crate = self.crate("a", files={"README.md": "MIT\n"})
        with self.assertRaises(notices.Missing):
            notices.crate_texts(crate, {})

    def test_a_notice_alone_is_not_a_licence_text(self):
        crate = self.crate("a", files={"NOTICE": "a notice\n", "COPYRIGHT": "see the licences\n"})
        with self.assertRaises(notices.Missing):
            notices.crate_texts(crate, {})

    def test_a_header_that_only_points_at_a_licence_is_not_its_text(self):
        header = "Copyright 2020 A\n\nLicensed under the Apache License, Version 2.0 (the \"License\"); you may not " \
                 "use this file except in compliance with the License. You may obtain a copy of the License at " \
                 "http://www.apache.org/licenses/LICENSE-2.0\n"
        crate = self.crate("a", files={"LICENSE": header})
        with self.assertRaises(notices.Missing):
            notices.crate_texts(crate, {})

    def test_the_grant_of_each_licence_in_use_is_recognised(self):
        grants = ["Permission is hereby\ngranted, free of charge", "TERMS AND CONDITIONS FOR USE, REPRODUCTION",
                  "Redistribution and use in source and binary forms", "Permission to use, copy, modify",
                  "Permission is granted to anyone to use this software", "1.1. \"Contributor\" means each individual or legal entity that creates, contributes to",
                  "This is free and unencumbered software released into the public domain", "Creative Commons Legal Code"]
        for number, grant in enumerate(grants):
            crate = self.crate(f"g{number}", files={"LICENSE": grant + " and so on." * 20})
            self.assertEqual(len(notices.crate_texts(crate, {})), 1, grant)

    def test_a_supplement_entry_for_the_same_name_and_version_gives_the_text(self):
        self.write("texts/up-LICENSE", MIT)
        crate = self.crate("a")
        supplement = {"a 1.0.0": {"texts": ["up-LICENSE"], "from": "somewhere"}}
        texts = notices.crate_texts(crate, supplement, os.path.join(self.tmp, "texts"))
        self.assertEqual(texts, [("up-LICENSE", MIT)])

    def test_a_supplement_entry_for_another_version_does_not_count(self):
        self.write("texts/up-LICENSE", MIT)
        crate = self.crate("a", version="1.0.1")
        with self.assertRaises(notices.Missing):
            notices.crate_texts(crate, {"a 1.0.0": {"texts": ["up-LICENSE"], "from": "x"}},
                                os.path.join(self.tmp, "texts"))

    def test_a_link_checked_out_as_a_text_file_is_followed(self):
        # Git on Windows can write a symlink as a file that holds the path it points at.
        self.write("LICENSE-APACHE", APACHE)
        crate = self.crate("a", files={"LICENSE-APACHE": "../LICENSE-APACHE"}, source="git")
        self.assertEqual(notices.crate_texts(crate, {}), [("LICENSE-APACHE", APACHE)])

    def test_a_link_that_leads_nowhere_is_missing_not_a_licence(self):
        crate = self.crate("a", files={"LICENSE-APACHE": "../../nowhere/LICENSE"}, source="git")
        with self.assertRaises(notices.Missing):
            notices.crate_texts(crate, {})

    def test_an_empty_licence_file_is_missing(self):
        crate = self.crate("a", files={"LICENSE": "\n"})
        with self.assertRaises(notices.Missing):
            notices.crate_texts(crate, {})


class Collect(Folder):
    def test_every_missing_crate_is_named_at_once(self):
        crates = [self.crate("a"), self.crate("b"), self.crate("c", files={"LICENSE": MIT})]
        with self.assertRaises(notices.Missing) as caught:
            notices.collect(crates, {})
        self.assertIn("a 1.0.0", str(caught.exception))
        self.assertIn("b 1.0.0", str(caught.exception))
        self.assertNotIn("c 1.0.0", str(caught.exception))


class Render(Folder):
    def render(self, crates, extras=()):
        return notices.render(notices.collect(crates, {}), list(extras), "0.0.1",
                              "x86_64-pc-windows-msvc", "GPL TEXT OF THE PRODUCT")

    def test_it_holds_the_products_own_licence_and_where_the_source_is(self):
        text = self.render([self.crate("a", files={"LICENSE": MIT})])
        self.assertIn("GPL TEXT OF THE PRODUCT", text)
        self.assertIn("GPL-3.0-only", text)
        self.assertIn("https://github.com/davidbejar/gitmedussa", text)
        self.assertIn("0.0.1", text)
        self.assertIn("x86_64-pc-windows-msvc", text)

    def test_it_lists_each_crate_with_version_licence_and_source(self):
        text = self.render([self.crate("a", files={"LICENSE": MIT}, license="MIT"),
                            self.crate("b", "2.0.0", files={"LICENSE": APACHE}, license="Apache-2.0", source="git")])
        self.assertIn("a 1.0.0 (MIT) https://crates.io/crates/a/1.0.0", text)
        self.assertIn("b 2.0.0 (Apache-2.0) https://example.invalid/repo at abcdef", text)

    def test_one_text_is_printed_once_with_every_crate_that_carries_it(self):
        text = self.render([self.crate("a", files={"LICENSE": APACHE}),
                            self.crate("b", files={"LICENSE-APACHE": APACHE.replace("\n", "\r\n")})])
        self.assertEqual(text.count("TERMS AND CONDITIONS FOR USE"), 1)
        block = text[:text.index("TERMS AND CONDITIONS FOR USE")]
        self.assertIn("a 1.0.0", block.rsplit("=" * 78, 2)[1])
        self.assertIn("b 1.0.0", block.rsplit("=" * 78, 2)[1])

    def test_the_order_of_the_crates_does_not_change_the_file(self):
        a = self.crate("a", files={"LICENSE": MIT})
        b = self.crate("b", files={"LICENSE": APACHE})
        self.assertEqual(self.render([a, b]), self.render([b, a]))

    def test_no_folder_of_the_build_machine_is_in_the_file(self):
        text = self.render([self.crate("a", files={"LICENSE": MIT})])
        self.assertNotIn(self.tmp, text)

    def test_the_products_own_crates_are_not_listed_as_third_party(self):
        own = self.crate("gitmedussa", files={"LICENSE": MIT})
        own["source"] = None
        other = self.crate("a", files={"LICENSE": MIT})
        self.assertNotIn("gitmedussa 1.0.0", self.render([own, other]))

    def test_a_crate_from_a_folder_that_is_not_the_products_is_third_party(self):
        # A copy of someone's crate kept in the repository has no source either: it is listed, and
        # without a licence text it stops the build like any other.
        copied = self.crate("borrowed", files={"LICENSE": MIT})
        copied["source"] = None
        text = self.render([copied, self.crate("gitmedussa-core", files={"README.md": "own\n"})
                            | {"source": None}])
        self.assertIn("borrowed 1.0.0 (MIT) https://github.com/davidbejar/gitmedussa", text)
        self.assertNotIn("gitmedussa-core 1.0.0", text)
        bare = self.crate("bare")
        bare["source"] = None
        with self.assertRaises(notices.Missing):
            notices.collect([bare], {})

    def test_a_text_for_code_inside_a_crate_is_added_when_that_crate_is_shipped(self):
        self.write("texts/x-LICENSE", "Copyright (c) Borrowed. Permission is hereby granted to all who ask for it.\n")
        extra = {"title": "Code borrowed by a", "crates": ["a"], "texts": ["x-LICENSE"]}
        absent = {"title": "Code borrowed by z", "crates": ["z"], "texts": ["x-LICENSE"]}
        chosen = notices.extra_texts([extra, absent], {"a"}, os.path.join(self.tmp, "texts"))
        self.assertEqual([title for title, _ in chosen], ["Code borrowed by a"])
        self.assertIn("Copyright (c) Borrowed", self.render([self.crate("a", files={"LICENSE": MIT})], chosen))

    def test_an_extra_without_crates_is_always_added(self):
        self.write("texts/std", MIT)
        chosen = notices.extra_texts([{"title": "Standard library", "texts": ["std"]}], set(),
                                     os.path.join(self.tmp, "texts"))
        self.assertEqual(chosen, [("Standard library", [("std", MIT)])])


class BuildOnlyPage(Folder):
    def test_it_names_each_crate_used_only_to_build_without_versions(self):
        build_only = [self.crate("syn", "2.0.0", license="MIT OR Apache-2.0"), self.crate("cc", "1.2.0")]
        page = notices.build_only_page(build_only, set())
        self.assertIn("| `cc` | MIT |", page)
        self.assertIn("| `syn` | MIT OR Apache-2.0 |", page)
        self.assertNotIn("2.0.0", page)
        self.assertLess(page.index("`cc`"), page.index("`syn`"))

    def test_build_only_is_judged_for_each_target_by_itself(self):
        libc, syn, own = self.crate("libc"), self.crate("syn"), dict(self.crate("mine"), source=None)
        built = {(c["name"], c["version"]): c for c in (libc, syn, own)}
        # In the program on one system, there only for the build on another: still named.
        self.assertEqual([c["name"] for c in notices.only_to_build(built, [libc])], ["syn"])
        self.assertEqual([c["name"] for c in notices.only_to_build(built, [])], ["libc", "syn"])

    def test_unicode_properties_is_named_while_it_is_in_the_lock_file(self):
        self.assertIn("unicode-properties", notices.build_only_page([], {"unicode-properties"}))
        self.assertNotIn("unicode-properties", notices.build_only_page([], set()))


class CommittedFiles(unittest.TestCase):
    """The supplement the repository carries."""

    def test_every_text_the_supplement_names_exists_and_every_text_is_named(self):
        supplement = notices.load_supplement()
        named = {t for e in supplement["crates"].values() for t in e["texts"]}
        named |= {t for e in supplement["extra"] for t in e["texts"]}
        self.assertEqual(named, set(os.listdir(os.path.join(HERE, "texts"))))

    def test_every_entry_says_where_its_text_is_from(self):
        supplement = notices.load_supplement()
        for key, entry in supplement["crates"].items():
            self.assertTrue(entry["from"].startswith("https://"), key)
        for entry in supplement["extra"]:
            self.assertTrue(entry["from"].startswith("https://"), entry["title"])


    def test_the_queue_copied_into_futures_channel_keeps_its_notice(self):
        # futures-channel's own licence files are MIT and Apache-2.0. The queue in
        # src/mpsc/queue.rs is Dmitry Vyukov's, under a BSD licence written only in that source
        # file, which asks for its reproduction with a binary.
        extras = notices.extra_texts(notices.load_supplement()["extra"], {"futures-channel"})
        text = "\n".join(text for _, texts in extras for _, text in texts)
        self.assertIn("Copyright (c) 2010-2011 Dmitry Vyukov", text)
        self.assertIn("Redistributions in binary form must reproduce", text)


    def test_the_display_link_code_in_gpuis_macos_platform_keeps_its_licence(self):
        # crates/gpui_platform_macos/src/display_link.rs: "Derived from display-link crate under
        # the following license", an MIT licence that the crate GPUI's files do not carry.
        supplement = notices.load_supplement()["extra"]
        entry = [e for e in supplement if "display-link" in e["title"]]
        self.assertEqual(len(entry), 1)
        self.assertEqual(entry[0]["crates"], ["gpui_platform_macos"])
        text = "".join(t for _, texts in notices.extra_texts(entry, {"gpui_platform_macos"}) for _, t in texts)
        self.assertIn("Permission is hereby granted", " ".join(text.split()))

    def test_the_objc2_crates_without_a_licence_file_of_their_own_say_so_and_give_the_mit_text(self):
        # At the commits these four versions were published from, upstream has LICENSE.md only,
        # which says they are MIT and holds no MIT text.
        supplement = notices.load_supplement()["crates"]
        for key in ("block2 0.6.2", "objc2 0.6.5", "objc2-encode 4.1.0", "objc2-foundation 0.3.2"):
            texts = supplement[key]["texts"]
            self.assertEqual(texts, ["objc2-LICENSE.md", "objc2-LICENSE.txt"], key)
            self.assertTrue(supplement[key]["also_from"].startswith("https://"), key)


class Installers(unittest.TestCase):
    """The three installers put the file beside the program, and their smoke tests look for it."""

    def read(self, *parts):
        with open(os.path.join(ROOT, *parts), encoding="utf-8") as f:
            return f.read()

    def test_the_package_workflow_makes_the_file_and_hands_it_to_both_installer_steps(self):
        workflow = self.read(".github", "workflows", "package.yml")
        self.assertIn("packaging/notices/notices.py --target \"$MATRIX_TARGET\"", workflow)
        self.assertIn("\"target/notices/THIRD-PARTY-NOTICES.txt\"", workflow)
        self.assertIn("//DNoticesFile=", workflow)
        self.assertLess(workflow.index("notices.py --target"), workflow.index("build-dmg.sh"))

    def test_the_dmg_holds_it_in_the_resources_of_the_app_before_it_is_signed(self):
        script = self.read("packaging", "macos", "build-dmg.sh")
        copy = script.index('"$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"')
        self.assertLess(copy, script.index("codesign --force"))

    def test_the_windows_installer_puts_it_beside_the_program(self):
        script = self.read("packaging", "windows", "gitmedussa.iss")
        self.assertIn('Source: "{#NoticesFile}"; DestDir: "{app}"; DestName: "THIRD-PARTY-NOTICES.txt"', script)
        self.assertIn("#ifndef NoticesFile", script)

    def test_both_smoke_tests_fail_without_it(self):
        self.assertIn("THIRD-PARTY-NOTICES.txt", self.read("packaging", "macos", "smoke-test.sh"))
        self.assertIn("THIRD-PARTY-NOTICES.txt", self.read("packaging", "windows", "smoke-test.ps1"))

    def test_the_application_opens_the_name_the_installers_use(self):
        source = self.read("crates", "gitmedussa", "src", "third_party.rs")
        self.assertIn('"THIRD-PARTY-NOTICES.txt"', source)


if __name__ == "__main__":
    unittest.main()
