#!/usr/bin/env python3
"""Run check-specs.py against small disposable `specs/` trees.

Each test starts from a valid tree, breaks one thing, and checks the
diagnostic and the exit code. Run: python3 scripts/tests/test_check_specs.py
"""
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "check-specs.py"

README = """\
# Specifications

## Sizes

Text.

## Requirement IDs

| Prefix | Spec |
|---|---|
| `AB-nn` | [alpha](capabilities/alpha/spec.md) |
| `ABX-nn` | [alpha mixed](capabilities/alpha/spec.md#mixed) |
| `CD-nn` | [delta](capabilities/delta/spec.md) |
"""

INDEX = """\
# Spec index

## Capability specs

| Capability | Spec | Status |
|---|---|---|
| Alpha | [alpha](capabilities/alpha/spec.md) | Draft |
| Delta | [delta](capabilities/delta/spec.md) | Draft |

## Change specs

| Date | Change | Capability | Status |
|---|---|---|---|
| | None yet | | |
"""

ALPHA = """\
# Capability: alpha

Rules: [AGENTS.md](../../../AGENTS.md#cross-cutting-changes),
[sizes](../../README.md#sizes), [below](#mixed), [web](https://example.com/x).

| ID | Requirement | Source | Verify |
|---|---|---|---|
| AB-01 | One. See CD-01. | AGENTS.md | Review |
| AB-02 | Two, after AB-01. | AGENTS.md | Review |

## Mixed

| ID | Requirement | Source | Verify |
|---|---|---|---|
| ABX-01 | Mixed, see `AB-02`. | AGENTS.md | Review |

```text
[not a link](missing.md) and AB-99 in a code block
```

<!-- [not a link either](missing.md) -->
"""

DELTA = """\
# Capability: delta

| ID | Requirement | Source | Verify |
|---|---|---|---|
| CD-01 | Delta. Withdrawn (2026-11-29): example. | AGENTS.md | Review |
"""

TEMPLATE_SPEC = """\
# Change: <what is added>

Status:* Draft | Reviewed by <who> on <date> | Implemented in #PR | Partly: <what> | Withdrawn: <why>
Files:* spec.md <!-- add examples.md, tasks.md -->

<!-- More rows go in examples.md; link it: [examples.md](examples.md). -->

| ID | How | Verify |
|---|---|---|
| AB-01 | <how> | <test> |
"""

TEMPLATE_TASKS = """\
# Tasks: <what is added>

Spec: [spec.md](spec.md)
"""

AGENTS = """\
# Repository rules

### Cross-cutting changes

Text.
"""


def change_spec(files="spec.md", status="Draft", extra=""):
    return textwrap.dedent(
        f"""\
        # Change: ruby

        Date:* 2026-12-01
        Status:* {status}
        Capability:* alpha
        Files:* {files}

        Applies AB-01.
        {extra}
        """
    )


class CheckSpecs(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="check specs ")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.write("AGENTS.md", AGENTS)
        self.write("specs/README.md", README)
        self.write("specs/INDEX.md", INDEX)
        self.write("specs/capabilities/alpha/spec.md", ALPHA)
        self.write("specs/capabilities/delta/spec.md", DELTA)
        self.write("specs/templates/spec.md", TEMPLATE_SPEC)
        self.write("specs/templates/tasks.md", TEMPLATE_TASKS)

    def write(self, rel, text):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def edit(self, rel, old, new):
        path = self.root / rel
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text, f"fixture {rel} lacks {old!r}")
        path.write_text(text.replace(old, new, 1), encoding="utf-8")

    def add_change(self, files="spec.md", status="Draft", index_status="Draft",
                   extra="", listed=True):
        folder = "specs/changes/alpha/2026-12-01-ruby"
        self.write(f"{folder}/spec.md", change_spec(files, status, extra))
        if listed:
            self.edit(
                "specs/INDEX.md",
                "| | None yet | | |",
                "| 2026-12-01 | [ruby](changes/alpha/2026-12-01-ruby/spec.md)"
                f" | alpha | {index_status} |",
            )
        return folder

    def run_check(self):
        result = subprocess.run(
            [sys.executable, "-I", str(SCRIPT), "--root", str(self.root)],
            capture_output=True, text=True, check=False,
        )
        return result.returncode, result.stdout + result.stderr

    def assert_ok(self):
        code, out = self.run_check()
        self.assertEqual(code, 0, out)
        self.assertIn("check-specs: ok", out)

    def assert_fails(self, *fragments):
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        for fragment in fragments:
            self.assertIn(fragment, out)
        return out

    # Valid trees

    def test_valid_tree_passes(self):
        self.assert_ok()

    def test_change_folder_without_optional_files_passes(self):
        self.add_change(files="spec.md")
        self.assert_ok()

    def test_change_folder_with_listed_optional_file_passes(self):
        folder = self.add_change(
            files="spec.md, examples.md", extra="See [examples](examples.md).")
        self.write(f"{folder}/examples.md", "# Examples\n\nSpec: [spec.md](spec.md)\n")
        self.assert_ok()

    def test_repeated_heading_gets_a_numbered_anchor(self):
        self.edit("specs/capabilities/delta/spec.md", "# Capability: delta\n",
                  "# Capability: delta\n\n## Notes\n\n## Notes\n\nSee [second](#notes-1).\n")
        self.assert_ok()

    def test_explicit_html_anchor_is_a_target(self):
        self.edit("specs/capabilities/delta/spec.md", "# Capability: delta\n",
                  '# Capability: delta\n\n<a id="pinned"></a>\n\n[here](#pinned)\n')
        self.assert_ok()

    def test_specs_directory_missing_is_a_usage_error(self):
        empty = tempfile.TemporaryDirectory(prefix="no specs ")
        self.addCleanup(empty.cleanup)
        result = subprocess.run(
            [sys.executable, "-I", str(SCRIPT), "--root", empty.name],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)

    # Links and anchors

    def test_broken_relative_link_is_reported_with_file_and_line(self):
        self.edit("specs/capabilities/delta/spec.md", "# Capability: delta\n",
                  "# Capability: delta\n\nSee [gone](../gone/spec.md).\n")
        self.assert_fails("specs/capabilities/delta/spec.md:3:",
                          "broken link ../gone/spec.md")

    def test_missing_anchor_in_another_file_is_reported(self):
        self.edit("specs/capabilities/alpha/spec.md", "#cross-cutting-changes",
                  "#cross-cutting")
        self.assert_fails("specs/capabilities/alpha/spec.md:3:",
                          "no anchor #cross-cutting in AGENTS.md")

    def test_missing_local_anchor_is_reported(self):
        self.edit("specs/capabilities/alpha/spec.md", "(#mixed)", "(#mixd)")
        self.assert_fails("no anchor #mixd in specs/capabilities/alpha/spec.md")

    def test_link_with_the_wrong_case_is_reported(self):
        # macOS and Windows resolve it, Linux CI and GitHub do not.
        self.edit("specs/capabilities/delta/spec.md", "# Capability: delta\n",
                  "# Capability: delta\n\nSee [alpha](../Alpha/spec.md).\n")
        self.assert_fails("specs/capabilities/delta/spec.md:3:",
                          "broken link ../Alpha/spec.md")

    def test_link_that_leaves_the_repository_is_reported(self):
        self.edit("specs/capabilities/delta/spec.md", "# Capability: delta\n",
                  "# Capability: delta\n\n[out](../../../../outside.md)\n")
        self.assert_fails("leaves the repository")

    # Requirement IDs

    def test_duplicate_id_is_reported_with_both_places(self):
        self.edit("specs/capabilities/alpha/spec.md",
                  "| AB-02 | Two, after AB-01.", "| AB-01 | Two, after AB-01.")
        self.assert_fails("duplicate requirement AB-01",
                          "first defined at specs/capabilities/alpha/spec.md:8")

    def test_reference_to_undefined_id_is_reported(self):
        self.edit("specs/capabilities/alpha/spec.md", "See CD-01.", "See CD-07.")
        self.assert_fails("specs/capabilities/alpha/spec.md:8:",
                          "CD-07 is not defined")

    def test_reference_from_a_template_is_checked(self):
        self.edit("specs/templates/spec.md", "| AB-01 | <how>", "| AB-09 | <how>")
        self.assert_fails("specs/templates/spec.md", "AB-09 is not defined")

    def test_id_defined_outside_its_prefix_file_is_reported(self):
        self.edit("specs/capabilities/delta/spec.md",
                  "| CD-01 | Delta.", "| CD-01 | Delta. |\n| AB-03 | Misplaced.")
        self.assert_fails("AB-03 is defined here, but specs/README.md maps AB to "
                          "specs/capabilities/alpha/spec.md")

    def test_readme_without_id_table_is_reported(self):
        self.write("specs/README.md", "# Specifications\n\n## Sizes\n")
        self.assert_fails("specs/README.md", "no Requirement IDs table")

    # INDEX.md

    def test_capability_spec_missing_from_index_is_reported(self):
        self.edit("specs/INDEX.md",
                  "| Delta | [delta](capabilities/delta/spec.md) | Draft |\n", "")
        self.assert_fails("specs/capabilities/delta/spec.md: not listed in specs/INDEX.md")

    def test_index_entry_to_missing_spec_is_reported(self):
        self.edit("specs/INDEX.md", "capabilities/delta/spec.md",
                  "capabilities/delta/spek.md")
        self.assert_fails("specs/INDEX.md:", "broken link capabilities/delta/spek.md")

    def test_change_folder_missing_from_index_is_reported(self):
        self.add_change(listed=False)
        self.assert_fails("specs/changes/alpha/2026-12-01-ruby/spec.md: not listed "
                          "in specs/INDEX.md")

    # Templates and optional files

    def test_change_spec_linking_an_omitted_optional_file_is_reported(self):
        self.add_change(files="spec.md", extra="Plan: [plan.md](plan.md).")
        self.assert_fails("specs/changes/alpha/2026-12-01-ruby/spec.md",
                          "broken link plan.md")

    def test_files_line_naming_a_missing_file_is_reported(self):
        self.add_change(files="spec.md, tasks.md")
        self.assert_fails("Files: lists tasks.md, which the folder does not hold")

    def test_file_left_off_the_files_line_is_reported(self):
        folder = self.add_change(files="spec.md")
        self.write(f"{folder}/risks.md", "# Risks\n\nSpec: [spec.md](spec.md)\n")
        self.assert_fails("risks.md is in the folder but not on the Files: line")

    def test_change_folder_without_spec_is_reported(self):
        self.write("specs/changes/alpha/2026-12-01-ruby/tasks.md",
                   "# Tasks\n")
        self.assert_fails("specs/changes/alpha/2026-12-01-ruby: change folder has no spec.md")

    # Change folder paths: changes/<capability>/YYYY-MM-DD-<slug>/, where a
    # capability can be nested (code-analysis/dead-code).

    def list_change(self, link, capability, status="Draft"):
        self.edit("specs/INDEX.md", "| | None yet | | |",
                  f"| 2026-12-01 | [change]({link}) | {capability} | {status} |\n"
                  "| | None yet | | |")

    def test_language_and_library_change_folders_pass(self):
        for capability, slug in (("language-support", "ruby"),
                                 ("library-support", "svelte")):
            folder = f"specs/changes/{capability}/2026-12-01-{slug}"
            self.write(f"specs/changes/{capability}/README.md", "# Changes\n")
            self.write(f"{folder}/spec.md", change_spec())
            self.list_change(f"changes/{capability}/2026-12-01-{slug}/spec.md",
                             capability)
        code, out = self.run_check()
        self.assertEqual(code, 0, out)
        self.assertIn("2 change folders", out)

    def test_nested_analysis_change_folder_passes(self):
        folder = "specs/changes/code-analysis/dead-code/2026-12-01-unused-exports"
        self.write(f"{folder}/spec.md", change_spec())
        self.list_change(
            "changes/code-analysis/dead-code/2026-12-01-unused-exports/spec.md",
            "code-analysis/dead-code")
        code, out = self.run_check()
        self.assertEqual(code, 0, out)
        self.assertIn("1 change folders", out)

    def test_nested_analysis_change_folder_missing_from_index_is_reported(self):
        folder = "specs/changes/code-analysis/dead-code/2026-12-01-unused-exports"
        self.write(f"{folder}/spec.md", change_spec())
        self.assert_fails(f"{folder}/spec.md: not listed in specs/INDEX.md")

    def test_nested_change_folder_without_spec_is_reported(self):
        folder = "specs/changes/code-analysis/dead-code/2026-12-01-unused-exports"
        self.write(f"{folder}/tasks.md", "# Tasks\n")
        out = self.assert_fails(f"{folder}: change folder has no spec.md")
        # The capability folders above it are not change folders.
        self.assertNotIn("specs/changes/code-analysis/dead-code:", out)
        self.assertNotIn("specs/changes/code-analysis:", out)

    def test_undated_folder_holding_files_is_still_a_change_folder(self):
        self.write("specs/changes/alpha/ruby/tasks.md", "# Tasks\n")
        self.assert_fails("specs/changes/alpha/ruby: change folder has no spec.md")

    def test_optional_template_linking_another_optional_template_is_reported(self):
        self.write("specs/templates/plan.md", "# Plan\n\nSpec: [spec.md](spec.md)\n")
        self.edit("specs/templates/tasks.md", "Spec: [spec.md](spec.md)",
                  "Spec: [spec.md](spec.md), plan: [plan.md](plan.md)")
        self.assert_fails("specs/templates/tasks.md:3:",
                          "template links to plan.md")

    # Status

    def test_change_status_outside_the_template_vocabulary_is_reported(self):
        self.add_change(status="Done", index_status="Done")
        self.assert_fails("Status: 'Done'")

    def test_index_status_that_disagrees_with_the_change_spec_is_reported(self):
        self.add_change(status="Implemented in #700", index_status="Draft")
        self.assert_fails("specs/INDEX.md:", "status 'Draft' but the spec says "
                          "'Implemented in #700'")

    def test_index_status_with_the_same_state_passes(self):
        self.add_change(status="Implemented in #700",
                        index_status="Implemented in #700")
        self.assert_ok()

    def test_index_status_with_the_same_pr_and_extra_text_passes(self):
        self.add_change(status="Implemented in #700",
                        index_status="Implemented in #700 (2026-12-03)")
        self.assert_ok()

    def test_index_status_with_a_different_pr_is_reported(self):
        self.add_change(status="Implemented in #700",
                        index_status="Implemented in #701")
        self.assert_fails("specs/INDEX.md:", "status 'Implemented in #701' but the "
                          "spec says 'Implemented in #700'")

    def test_index_status_with_a_longer_pr_number_is_reported(self):
        self.add_change(status="Implemented in #700",
                        index_status="Implemented in #7001")
        self.assert_fails("status 'Implemented in #7001' but the spec says "
                          "'Implemented in #700'")

    def test_other_states_match_by_state_only(self):
        # Only "Implemented in #PR" carries a value the INDEX row must repeat.
        # The other forms take free text, which a row may shorten.
        cases = (
            ("Draft", "Draft"),
            ("Reviewed by J. Doe on 2026-12-02", "Reviewed by J. Doe on 2026-12-02"),
            ("Partly: parser only, hooks later", "Partly: parser only"),
            ("Withdrawn: superseded by #702", "Withdrawn: superseded"),
        )
        for status, index_status in cases:
            with self.subTest(status=status):
                self.write("specs/INDEX.md", INDEX)
                self.add_change(status=status, index_status=index_status)
                self.assert_ok()

    def test_other_state_shown_as_a_different_state_is_reported(self):
        self.add_change(status="Partly: parser only", index_status="Draft")
        self.assert_fails("status 'Draft' but the spec says 'Partly: parser only'")


if __name__ == "__main__":
    unittest.main()
