"""INDEXING CASE: intentionally duplicated code.

``normalize_name_a`` and ``normalize_name_b`` have identical bodies; the two
``Score*`` classes are structural copies. A duplicate detector should group
them; both groups are listed in ``expected-index/``.
"""

from __future__ import annotations


def normalize_name_a(raw: str) -> str:
    parts = [part for part in raw.strip().split() if part]
    return " ".join(part.capitalize() for part in parts)


def normalize_name_b(raw: str) -> str:
    parts = [part for part in raw.strip().split() if part]
    return " ".join(part.capitalize() for part in parts)


class ScoreKeeperA:
    def __init__(self) -> None:
        self.points: list[int] = []

    def add(self, value: int) -> None:
        if value < 0:
            raise ValueError("negative score")
        self.points.append(value)

    def average(self) -> float:
        if not self.points:
            return 0.0
        return sum(self.points) / len(self.points)


class ScoreKeeperB:
    def __init__(self) -> None:
        self.points: list[int] = []

    def add(self, value: int) -> None:
        if value < 0:
            raise ValueError("negative score")
        self.points.append(value)

    def average(self) -> float:
        if not self.points:
            return 0.0
        return sum(self.points) / len(self.points)
