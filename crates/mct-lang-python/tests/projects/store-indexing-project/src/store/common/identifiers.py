"""Deterministic identifier generation."""

from __future__ import annotations

import itertools
from collections import defaultdict
from collections.abc import Iterator


class IdGenerator:
    """Produces readable, sequential identifiers such as ``prd-000001``."""

    def __init__(self, width: int = 6) -> None:
        self._width = width
        self._counters: dict[str, Iterator[int]] = defaultdict(lambda: itertools.count(1))

    def next_id(self, prefix: str) -> str:
        number = next(self._counters[prefix])
        return f"{prefix}-{number:0{self._width}d}"

    def reset(self) -> None:
        self._counters.clear()

    @property
    def width(self) -> int:
        return self._width


_default_generator = IdGenerator()


def new_id(prefix: str) -> str:
    """Return the next identifier from the process-wide generator."""
    return _default_generator.next_id(prefix)


def reset_default_generator() -> None:
    _default_generator.reset()


def split_id(identifier: str) -> tuple[str, int]:
    """Split ``prd-000012`` into ``("prd", 12)``."""
    prefix, _, number = identifier.rpartition("-")
    return prefix, int(number)
