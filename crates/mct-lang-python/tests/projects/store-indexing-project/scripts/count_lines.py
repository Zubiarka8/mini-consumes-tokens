"""Count nonblank Python lines, application and tests separately.

Usage: python3 scripts/count_lines.py
"""

from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GROUPS = {"application": ROOT / "src", "tests": ROOT / "tests", "scripts": ROOT / "scripts"}


def count_file(path: Path) -> int:
    with path.open(encoding="utf-8") as handle:
        return sum(1 for line in handle if line.strip())


def count_group(directory: Path) -> tuple[int, int]:
    files = sorted(directory.rglob("*.py")) if directory.exists() else []
    return len(files), sum(count_file(path) for path in files)


def main() -> None:
    for name, directory in GROUPS.items():
        files, lines = count_group(directory)
        print(f"{name:<12} {files:>4} files {lines:>6} nonblank lines")


if __name__ == "__main__":
    main()
