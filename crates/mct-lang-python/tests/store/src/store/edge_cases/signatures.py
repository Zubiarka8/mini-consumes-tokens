"""INDEXING CASE: every kind of parameter and return shape.

Nothing here is used by the store itself; the module exists so that parameter
extraction and return annotations can be checked against a known source.
"""

from __future__ import annotations

from collections.abc import Callable, Iterable
from typing import Any, Literal, Optional, Union


def positional_only(first: int, second: int = 2, /) -> int:
    return first + second


def keyword_only(name: str, *, upper: bool = False, suffix: str = "") -> str:
    text = name.upper() if upper else name
    return text + suffix


def mixed_kinds(a: int, b: int = 1, /, c: int = 2, *args: int, d: int, e: int = 5, **kwargs: Any) -> dict[str, int]:
    result = {"a": a, "b": b, "c": c, "d": d, "e": e}
    result["extra"] = sum(args) + len(kwargs)
    return result


def optional_values(value: Optional[int] = None, fallback: Union[int, str, None] = None) -> int | str | None:
    if value is not None:
        return value
    return fallback


def returns_nothing(items: list[int]) -> None:
    items.append(0)


def no_annotations(left, right=3, *rest, flag=False, **options):
    if flag:
        return None
    return left + right + len(rest) + len(options)


def multiple_return_paths(value: int) -> str | None:
    if value < 0:
        return None
    if value == 0:
        return "zero"
    return "positive"


def literal_return(kind: Literal["a", "b"]) -> Literal[1, 2]:
    return 1 if kind == "a" else 2


def callable_parameter(action: Callable[[int], int], values: Iterable[int]) -> list[int]:
    return [action(value) for value in values]


def default_expression(limit: int = 2 * 3 + 1, names: tuple[str, ...] = ("x", "y")) -> int:
    return limit + len(names)


def forward_reference(node: "TreeNode") -> "TreeNode | None":
    return node.parent


class TreeNode:
    """A class referenced before its definition by :func:`forward_reference`."""

    parent: "TreeNode | None" = None

    def __init__(self, label: str, parent: "TreeNode | None" = None) -> None:
        self.label = label
        self.parent = parent

    def depth(self) -> int:
        node, count = self, 0
        while node.parent is not None:
            node = node.parent
            count += 1
        return count
