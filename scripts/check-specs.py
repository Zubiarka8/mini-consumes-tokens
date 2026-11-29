#!/usr/bin/env python3
"""Check the structure and cross-references of `specs/`.

Checks only what a convention written in specs/README.md, specs/INDEX.md or
specs/templates/ makes unambiguous:

- relative links and `#anchors` in every specs/**/*.md resolve, with the exact
  case of each path component, and stay inside the repository;
- requirement IDs (the prefixes of the "Requirement IDs" table in
  specs/README.md) are defined once, in the file that table names, and every
  reference to one is defined;
- specs/INDEX.md lists every capability spec file and every change folder;
- each change folder (changes/<capability>/YYYY-MM-DD-<slug>/, with a nested
  capability such as code-analysis/dead-code allowed) has a spec.md whose
  `Files:` line matches the folder;
- an optional template links only to spec.md, so a change folder that omits
  a template keeps no broken link;
- a change spec's `Status:` uses the template's forms, and its INDEX row shows
  the same state, with the same PR number for `Implemented in #PR`.

It does not judge whether a requirement is right, whether its source says
what the spec claims, or whether a test named in a Verify cell exists. Those
need a reviewer. Exit codes: 0 ok, 1 problems found, 2 usage error.
"""

from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path
from urllib.parse import unquote

FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
COMMENT = re.compile(r"<!--.*?(?:-->|\Z)", re.S)
INLINE_CODE = re.compile(r"`+[^`\n]*`+")
LINK = re.compile(
    r"!?\[(?:[^\[\]\n]|\[[^\]\n]*\])*\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)"
)
REFERENCE_DEF = re.compile(r"^ {0,3}\[[^\]]+\]:\s*<?(\S+?)>?(?:\s+\".*\")?\s*$", re.M)
HEADING = re.compile(r"^ {0,3}(#{1,6})\s+(.*?)\s*#*\s*$")
HTML_ANCHOR = re.compile(r"<a\s[^>]*\b(?:id|name)=\"([^\"]+)\"", re.I)
SCHEME = re.compile(r"^[a-zA-Z][a-zA-Z0-9+.-]*:")
ID_PREFIX_ROW = re.compile(r"^\|\s*`([A-Z]+)-nn`\s*\|\s*\[[^\]]*\]\(([^)#\s]+)")
FILES_LINE = re.compile(r"^Files:\*?\s*(.*)$", re.M)
STATUS_LINE = re.compile(r"^Status:\*?\s*(.*?)\s*$", re.M)
CHANGE_NAME = re.compile(r"^\d{4}-\d{2}-\d{2}-.")
# A form's capture groups are values the INDEX row must repeat: the PR number.
# The other forms take free text, which a row may shorten.
STATUS_FORMS = (
    ("Draft", re.compile(r"^Draft\b")),
    ("Reviewed", re.compile(r"^Reviewed by \S.* on \S+")),
    ("Implemented", re.compile(r"^Implemented in #(\d+)")),
    ("Partly", re.compile(r"^Partly: \S")),
    ("Withdrawn", re.compile(r"^Withdrawn: \S")),
)
STATUS_HELP = "Draft, Reviewed by <who> on <date>, Implemented in #PR, Partly: <what>, Withdrawn: <why>"
OPTIONAL_TEMPLATE_TARGETS = {"spec.md"}


class Problems:
    def __init__(self, root: Path):
        self.root = root
        self.items: list[str] = []

    def add(self, path: Path, line: int | None, message: str) -> None:
        where = rel(self.root, path) + (f":{line}" if line else "")
        self.items.append(f"{where}: {message}")


def rel(root: Path, path: Path) -> str:
    try:
        return path.relative_to(root).as_posix()
    except ValueError:
        return path.as_posix()


def blank(match: re.Match) -> str:
    """Replace a match with spaces, keeping its newlines so lines stay put."""
    return re.sub(r"[^\n]", " ", match.group(0))


class Doc:
    """One Markdown file with code blocks and comments masked out."""

    def __init__(self, path: Path):
        self.path = path
        self.raw = path.read_text(encoding="utf-8")
        lines, fence = [], None
        for line in self.raw.split("\n"):
            opener = FENCE.match(line)
            if fence is None and opener:
                fence = opener.group(1)[0] * len(opener.group(1))
                lines.append("")
            elif fence is not None:
                if line.strip().startswith(fence) and set(line.strip()) <= {fence[0]}:
                    fence = None
                lines.append("")
            else:
                lines.append(line)
        # Text: fenced code blocks removed. Prose: HTML comments removed too.
        self.text = "\n".join(lines)
        self.prose = COMMENT.sub(blank, self.text)
        # Link text: inline code removed too, since `[a](b)` there is not a link.
        self.linkable = INLINE_CODE.sub(blank, self.prose)
        self._anchors: set[str] | None = None

    def line_of(self, offset: int) -> int:
        return self.prose.count("\n", 0, offset) + 1

    def links(self):
        for pattern in (LINK, REFERENCE_DEF):
            for match in pattern.finditer(self.linkable):
                yield self.line_of(match.start()), match.group(1)

    def anchors(self) -> set[str]:
        if self._anchors is None:
            seen: dict[str, int] = {}
            found = set(HTML_ANCHOR.findall(self.prose))
            for line in self.prose.split("\n"):
                heading = HEADING.match(line)
                if not heading:
                    continue
                base = slug(heading.group(2))
                count = seen.get(base, 0)
                seen[base] = count + 1
                found.add(base if count == 0 else f"{base}-{count}")
            self._anchors = found
        return self._anchors


def slug(text: str) -> str:
    """GitHub's heading anchor: rendered text, lowercased, punctuation dropped."""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"<[^>]+>", "", text).strip().lower()
    return "".join(
        "-" if ch == " " else ch for ch in text if ch.isalnum() or ch in "-_ "
    )


def exists_with_case(root: Path, path: Path) -> bool:
    """True when every component under root exists with this exact spelling."""
    current = root
    for part in path.relative_to(root).parts:
        try:
            if part not in os.listdir(current):
                return False
        except (NotADirectoryError, FileNotFoundError):
            return False
        current = current / part
    return True


class Checker:
    def __init__(self, root: Path):
        self.root = root
        self.specs = root / "specs"
        self.problems = Problems(root)
        self.docs: dict[Path, Doc] = {}
        self.link_count = 0

    def doc(self, path: Path) -> Doc:
        if path not in self.docs:
            self.docs[path] = Doc(path)
        return self.docs[path]

    def scope(self) -> list[Path]:
        return sorted(p for p in self.specs.rglob("*.md") if p.is_file())

    def resolve(self, source: Path, target: str):
        """(path, fragment) of a relative link, or None for an external one."""
        if SCHEME.match(target):
            return None
        path_part, _, fragment = target.partition("#")
        path_part = unquote(path_part)
        resolved = source if not path_part else Path(
            os.path.normpath(source.parent / path_part))
        return resolved, unquote(fragment)

    # Links and anchors

    def check_links(self, files: list[Path]) -> None:
        for path in files:
            for line, target in self.doc(path).links():
                self.link_count += 1
                self.check_link(path, line, target)

    def check_link(self, source: Path, line: int, target: str) -> None:
        resolved = self.resolve(source, target)
        if resolved is None:
            return
        path, fragment = resolved
        if not path.is_relative_to(self.root):
            self.problems.add(source, line, f"link {target} leaves the repository")
            return
        if not exists_with_case(self.root, path):
            self.problems.add(source, line, f"broken link {target}: no such file or directory")
            return
        if fragment and path.is_file() and path.suffix == ".md":
            if fragment not in self.doc(path).anchors():
                self.problems.add(
                    source, line, f"no anchor #{fragment} in {rel(self.root, path)}")

    # Requirement IDs

    def id_prefixes(self) -> dict[str, Path]:
        readme = self.specs / "README.md"
        if not readme.is_file():
            self.problems.add(readme, None, "missing; it holds the Requirement IDs table")
            return {}
        prefixes = {}
        for line in self.doc(readme).prose.split("\n"):
            row = ID_PREFIX_ROW.match(line)
            if row:
                prefixes[row.group(1)] = Path(
                    os.path.normpath(readme.parent / unquote(row.group(2))))
        if not prefixes:
            self.problems.add(readme, None, "no Requirement IDs table (rows like | `LS-nn` | [spec](path) |)")
        return prefixes

    def check_ids(self, files: list[Path]) -> int:
        prefixes = self.id_prefixes()
        if not prefixes:
            return 0
        alternatives = "|".join(sorted(prefixes, key=len, reverse=True))
        reference = re.compile(rf"\b(?:{alternatives})-\d{{2}}\b")
        definition = re.compile(rf"^\|\s*((?:{alternatives})-\d{{2}})\s*\|")
        defined: dict[str, tuple[Path, int]] = {}
        capabilities = self.specs / "capabilities"
        for path in files:
            if not path.is_relative_to(capabilities):
                continue
            for number, line in enumerate(self.doc(path).prose.split("\n"), 1):
                row = definition.match(line)
                if not row:
                    continue
                req = row.group(1)
                if req in defined:
                    first_path, first_line = defined[req]
                    self.problems.add(
                        path, number,
                        f"duplicate requirement {req}; first defined at "
                        f"{rel(self.root, first_path)}:{first_line}")
                    continue
                defined[req] = (path, number)
                home = prefixes[req.rsplit("-", 1)[0]]
                if path != home:
                    self.problems.add(
                        path, number,
                        f"{req} is defined here, but specs/README.md maps "
                        f"{req.rsplit('-', 1)[0]} to {rel(self.root, home)}")
        for path in files:
            doc = self.doc(path)
            # Comments count: a template's instructions cite IDs too.
            for match in reference.finditer(doc.text):
                if match.group(0) not in defined:
                    self.problems.add(path, doc.line_of(match.start()),
                                      f"{match.group(0)} is not defined in any capability spec")
        return len(defined)

    # INDEX.md, change folders and templates

    def index_links(self) -> dict[Path, int]:
        index = self.specs / "INDEX.md"
        if not index.is_file():
            self.problems.add(index, None, "missing")
            return {}
        listed = {}
        for line, target in self.doc(index).links():
            resolved = self.resolve(index, target)
            if resolved:
                listed.setdefault(resolved[0], line)
        return listed

    def check_index(self, files: list[Path], listed: dict[Path, int]) -> None:
        index = self.specs / "INDEX.md"
        for path in files:
            if path.is_relative_to(self.specs / "capabilities") and path not in listed:
                self.problems.add(path, None, f"not listed in {rel(self.root, index)}")

    def change_folders(self) -> list[Path]:
        """Folders under changes/<capability>/, where a capability can be nested
        (code-analysis/dead-code). Below the first level, a folder is a change
        folder when it has the template's YYYY-MM-DD-<slug> name or holds a .md
        file besides README.md. Any other folder is a capability folder. Change
        folders are not searched further."""
        changes = self.specs / "changes"
        if not changes.is_dir():
            return []
        found: list[Path] = []
        pending = [p for p in changes.iterdir() if p.is_dir()]
        while pending:
            parent = pending.pop()
            for folder in (p for p in parent.iterdir() if p.is_dir()):
                if CHANGE_NAME.match(folder.name) or any(
                        p.name != "README.md" for p in folder.glob("*.md")):
                    found.append(folder)
                else:
                    pending.append(folder)
        return sorted(found)

    def check_change_folders(self, listed: dict[Path, int]) -> None:
        index = self.specs / "INDEX.md"
        for folder in self.change_folders():
            spec = folder / "spec.md"
            if not spec.is_file():
                self.problems.add(folder, None, "change folder has no spec.md")
                continue
            text = self.doc(spec).raw
            self.check_files_line(folder, spec, text)
            status = self.check_status(spec, text)
            row = listed.get(spec) or listed.get(folder)
            if row is None:
                self.problems.add(spec, None, f"not listed in {rel(self.root, index)}")
            elif status:
                self.check_index_status(index, row, spec, status)

    def check_files_line(self, folder: Path, spec: Path, text: str) -> None:
        match = FILES_LINE.search(text)
        if not match:
            self.problems.add(spec, None, "no Files: line")
            return
        line = text.count("\n", 0, match.start()) + 1
        names = set(re.findall(r"[\w.-]+\.md", match.group(1).split("<!--")[0]))
        for name in sorted(names):
            if not (folder / name).is_file():
                self.problems.add(spec, line, f"Files: lists {name}, which the folder does not hold")
        for path in sorted(folder.glob("*.md")):
            if path.name not in names:
                self.problems.add(spec, line, f"{path.name} is in the folder but not on the Files: line")

    def check_status(self, spec: Path, text: str):
        match = STATUS_LINE.search(text)
        if not match:
            self.problems.add(spec, None, "no Status: line")
            return None
        value = match.group(1)
        for state, form in STATUS_FORMS:
            matched = form.match(value)
            if matched:
                return state, value, matched.groups()
        line = text.count("\n", 0, match.start()) + 1
        self.problems.add(spec, line, f"Status: {value!r} is not one of {STATUS_HELP}")
        return None

    def check_index_status(self, index: Path, line: int, spec: Path, status) -> None:
        lines = self.doc(index).prose.split("\n")
        header = None
        for number in range(line - 1, -1, -1):
            if not lines[number].lstrip().startswith("|"):
                break
            if re.match(r"^\s*\|[\s|:-]+\|\s*$", lines[number]) and number > 0:
                header = [cell.strip() for cell in lines[number - 1].strip().strip("|").split("|")]
                break
        if not header or "Status" not in header:
            self.problems.add(index, line, f"row for {rel(self.root, spec)} is not in a table with a Status column")
            return
        cells = [cell.strip() for cell in lines[line - 1].strip().strip("|").split("|")]
        shown = cells[header.index("Status")] if header.index("Status") < len(cells) else ""
        state, value, details = status
        matched = dict(STATUS_FORMS)[state].match(shown)
        if not matched or matched.groups() != details:
            self.problems.add(index, line, f"status {shown!r} but the spec says {value!r} ({rel(self.root, spec)})")

    def check_templates(self) -> None:
        templates = self.specs / "templates"
        if not templates.is_dir():
            return
        for path in sorted(templates.glob("*.md")):
            for line, target in self.doc(path).links():
                resolved = self.resolve(path, target)
                if resolved is None or resolved[0] == path:
                    continue
                name = target.partition("#")[0]
                if name not in OPTIONAL_TEMPLATE_TARGETS:
                    self.problems.add(
                        path, line,
                        f"template links to {name}; a change folder copies spec.md "
                        "and only the templates it needs, so link only to spec.md")

    def run(self) -> int:
        files = self.scope()
        self.check_links(files)
        ids = self.check_ids(files)
        listed = self.index_links()
        self.check_index(files, listed)
        self.check_change_folders(listed)
        self.check_templates()
        if self.problems.items:
            print("\n".join(self.problems.items))
            print(f"check-specs: {len(self.problems.items)} problem(s)")
            return 1
        print(f"check-specs: ok ({len(files)} files, {self.link_count} links, "
              f"{ids} requirement IDs, {len(self.change_folders())} change folders)")
        return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1],
                        help="repository root (default: this checkout)")
    args = parser.parse_args(argv)
    root = args.root.resolve()
    if not (root / "specs").is_dir():
        print(f"check-specs: no specs/ directory under {root}", file=sys.stderr)
        return 2
    return Checker(root).run()


if __name__ == "__main__":
    sys.exit(main())
