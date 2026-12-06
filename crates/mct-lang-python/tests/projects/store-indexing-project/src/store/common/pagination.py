"""Pagination helpers."""

from __future__ import annotations

from collections.abc import Iterable, Iterator, Sequence
from dataclasses import dataclass
from typing import Generic, TypeVar

from store.common.errors import ValidationError
from store.constants import DEFAULT_PAGE_SIZE, MAX_PAGE_SIZE

T = TypeVar("T")


@dataclass(frozen=True)
class Page(Generic[T]):
    items: tuple[T, ...]
    number: int
    size: int
    total: int

    @property
    def page_count(self) -> int:
        return max(1, -(-self.total // self.size))

    @property
    def has_next(self) -> bool:
        return self.number < self.page_count


def paginate(items: Sequence[T], number: int = 1, size: int = DEFAULT_PAGE_SIZE) -> Page[T]:
    if number < 1:
        raise ValidationError("page number starts at 1")
    if not 1 <= size <= MAX_PAGE_SIZE:
        raise ValidationError(f"page size must be between 1 and {MAX_PAGE_SIZE}")
    start = (number - 1) * size
    return Page(tuple(items[start:start + size]), number, size, len(items))


def chunked(values: Iterable[T], size: int) -> Iterator[list[T]]:
    """Yield consecutive lists of at most ``size`` values."""
    batch: list[T] = []
    for value in values:
        batch.append(value)
        if len(batch) == size:
            yield batch
            batch = []
    if batch:
        yield batch


def iter_pages(items: Sequence[T], size: int = DEFAULT_PAGE_SIZE) -> Iterator[Page[T]]:
    number = 1
    while True:
        page = paginate(items, number, size)
        yield page
        if not page.has_next:
            return
        number += 1
