"""INDEXING CASE: same names in different scopes, nested functions, closures.

``format_amount`` also exists in ``store.common.text``; ``DEFAULT_LABEL`` also
exists in ``store.constants``; ``total`` is used as a local in many places.
"""

from __future__ import annotations

from collections.abc import Callable

DEFAULT_LABEL = "shadowing-module"
counter = 0


def format_amount(value: int, *, currency: str = "EUR") -> str:
    """Same name as ``store.common.text.format_amount`` with another signature."""
    return f"{value} {currency}"


def total(values: list[int]) -> int:
    total = 0
    for value in values:
        total += value
    return total


def outer(multiplier: int) -> Callable[[int], int]:
    offset = 10

    def inner(value: int) -> int:
        offset = value + 1
        return offset * multiplier

    return inner


def counter_factory() -> Callable[[], int]:
    counter = 0

    def increment() -> int:
        nonlocal counter
        counter += 1
        return counter

    return increment


def bump_global() -> int:
    global counter
    counter += 1
    return counter


def parameter_shadows_global(counter: int) -> int:
    return counter * 2


def deeply_nested(level: int) -> int:
    def first(value: int) -> int:
        def second(value: int) -> int:
            def third(value: int) -> int:
                return value + level

            return third(value) + 1

        return second(value) + 1

    return first(level)


def comprehension_scopes(rows: list[list[int]]) -> list[int]:
    value = -1
    flat = [value for row in rows for value in row]
    return flat + [value]


def loop_variables(path_names: list[str]) -> list[str]:
    result: list[str] = []
    for name in path_names:
        label = name.strip()
        result.append(label)
    label = DEFAULT_LABEL
    result.append(label)
    return result


class Alpha:
    label = "alpha"

    def describe(self) -> str:
        label = self.label.upper()
        return label


class Beta:
    label = "beta"

    def describe(self) -> str:
        return self.label

    def format_amount(self, value: int) -> str:
        return format_amount(value)


def lambda_default_capture() -> list[Callable[[], int]]:
    return [lambda index=index: index for index in range(3)]
