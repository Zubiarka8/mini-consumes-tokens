"""INDEXING CASE: language constructs that stress symbol extraction.

Covers decorators with arguments, context managers, generators, asynchronous
functions, properties with setters, class and static methods, ``__slots__``,
multiple inheritance, enums with methods, exception chaining and protocols.
"""

from __future__ import annotations

import asyncio
import contextlib
import functools
from collections.abc import AsyncIterator, Callable, Iterator
from enum import Enum, IntEnum, auto
from typing import ClassVar, Protocol, runtime_checkable


def tagged(*tags: str) -> Callable[[Callable[..., object]], Callable[..., object]]:
    def decorator(function: Callable[..., object]) -> Callable[..., object]:
        @functools.wraps(function)
        def wrapper(*args: object, **kwargs: object) -> object:
            return function(*args, **kwargs)

        wrapper.tags = tags  # type: ignore[attr-defined]
        return wrapper

    return decorator


@tagged("alpha", "beta")
def decorated_function(value: int) -> int:
    return value * 2


class Temperature:
    __slots__ = ("_celsius",)
    freezing: ClassVar[float] = 0.0

    def __init__(self, celsius: float) -> None:
        self._celsius = celsius

    @property
    def celsius(self) -> float:
        return self._celsius

    @celsius.setter
    def celsius(self, value: float) -> None:
        self._celsius = value

    @property
    def fahrenheit(self) -> float:
        return self._celsius * 9 / 5 + 32

    @classmethod
    def from_fahrenheit(cls, value: float) -> Temperature:
        return cls((value - 32) * 5 / 9)

    @staticmethod
    def is_valid(value: float) -> bool:
        return value >= -273.15


class Resource:
    """A context manager written as a class."""

    opened: ClassVar[int] = 0

    def __init__(self, name: str) -> None:
        self.name = name
        self.active = False

    def __enter__(self) -> Resource:
        self.active = True
        Resource.opened += 1
        return self

    def __exit__(self, *exc_info: object) -> None:
        self.active = False


@contextlib.contextmanager
def managed(name: str) -> Iterator[Resource]:
    with Resource(name) as resource:
        yield resource


def countdown(start: int) -> Iterator[int]:
    while start > 0:
        yield start
        start -= 1


def delegating() -> Iterator[int]:
    yield from countdown(3)
    yield from (10, 20)


async def fetch_value(delay: float, value: int) -> int:
    await asyncio.sleep(delay)
    return value


async def async_numbers(limit: int) -> AsyncIterator[int]:
    for number in range(limit):
        yield await fetch_value(0, number)


async def gather_values() -> list[int]:
    return list(await asyncio.gather(fetch_value(0, 1), fetch_value(0, 2)))


class Loggable:
    def log_name(self) -> str:
        return "loggable"


class Serializable:
    def log_name(self) -> str:
        return "serializable"

    def serialize(self) -> str:
        return "{}"


class Combined(Loggable, Serializable):
    """Multiple inheritance; ``log_name`` resolves to Loggable."""

    def serialize(self) -> str:
        return super().serialize() + self.log_name()


@runtime_checkable
class Closeable(Protocol):
    def close(self) -> None: ...


class Priority(IntEnum):
    LOW = 1
    HIGH = 2

    def is_urgent(self) -> bool:
        return self is Priority.HIGH


class Direction(Enum):
    NORTH = auto()
    SOUTH = auto()

    def opposite(self) -> Direction:
        return Direction.SOUTH if self is Direction.NORTH else Direction.NORTH


class LowLevelError(Exception):
    pass


class HighLevelError(Exception):
    def __init__(self, message: str, cause: Exception | None = None) -> None:
        super().__init__(message)
        self.cause = cause


def chained_errors(value: int) -> int:
    try:
        return 10 // value
    except ZeroDivisionError as error:
        raise HighLevelError("division failed", error) from error
