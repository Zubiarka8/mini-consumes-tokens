"""A tiny unit of work that rolls in-memory repositories back on failure."""

from __future__ import annotations

from types import TracebackType
from typing import Any

from store.persistence.repository import InMemoryRepository


class UnitOfWork:
    """Context manager restoring every registered repository when the block raises."""

    def __init__(self, *repositories: InMemoryRepository[Any]) -> None:
        self._repositories = repositories
        self._saved: list[dict[str, Any]] = []
        self.rolled_back = False

    def __enter__(self) -> UnitOfWork:
        self._saved = [repository.snapshot_state() for repository in self._repositories]
        self.rolled_back = False
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc_value: BaseException | None,
        traceback: TracebackType | None,
    ) -> bool:
        if exc_type is not None:
            for repository, state in zip(self._repositories, self._saved, strict=True):
                repository.restore_state(state)
            self.rolled_back = True
        return False
