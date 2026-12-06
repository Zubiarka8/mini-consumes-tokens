"""INDEXING CASE: dead code. Nothing in this module is referenced anywhere.

The names start with ``unused_`` / ``Unused`` so a dead-code report can be
checked against the list in ``expected-index/``.
"""

from __future__ import annotations


def unused_helper(value: int) -> int:
    return value + 1


def unused_formatter(label: str, width: int = 10) -> str:
    return label.ljust(width)


class UnusedRegistry:
    entries: dict[str, int] = {}

    def register(self, key: str, value: int) -> None:
        self.entries[key] = value

    def lookup(self, key: str) -> int | None:
        return self.entries.get(key)


UNUSED_LIMIT = 99
