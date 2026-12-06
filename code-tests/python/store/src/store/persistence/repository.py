"""Repository abstraction and its in-memory implementation."""

from __future__ import annotations

import copy
from abc import ABC, abstractmethod
from collections.abc import Callable, Iterator
from typing import Generic, TypeVar

from store.common.entities import Entity
from store.common.errors import ConflictError, NotFoundError

E = TypeVar("E", bound=Entity)


class Repository(ABC, Generic[E]):
    """Storage contract used by every service."""

    entity_name: str = "entity"

    @abstractmethod
    def add(self, entity: E) -> E:
        """Store a new entity."""

    @abstractmethod
    def get(self, entity_id: str) -> E:
        """Return an entity or raise :class:`NotFoundError`."""

    @abstractmethod
    def find(self, entity_id: str) -> E | None:
        """Return an entity or ``None``."""

    @abstractmethod
    def update(self, entity: E) -> E:
        """Replace an existing entity."""

    @abstractmethod
    def remove(self, entity_id: str) -> None:
        """Delete an entity."""

    @abstractmethod
    def list_all(self) -> list[E]:
        """Return every stored entity."""

    def count(self) -> int:
        return len(self.list_all())

    def exists(self, entity_id: str) -> bool:
        return self.find(entity_id) is not None

    def find_where(self, predicate: Callable[[E], bool]) -> list[E]:
        return [entity for entity in self.list_all() if predicate(entity)]

    def first_where(self, predicate: Callable[[E], bool]) -> E | None:
        for entity in self.list_all():
            if predicate(entity):
                return entity
        return None

    def __iter__(self) -> Iterator[E]:
        return iter(self.list_all())

    def __len__(self) -> int:
        return self.count()


class InMemoryRepository(Repository[E]):
    """Dictionary-backed repository that keeps insertion order."""

    def __init__(self) -> None:
        self._items: dict[str, E] = {}

    def add(self, entity: E) -> E:
        if entity.id in self._items:
            raise ConflictError(f"{self.entity_name} '{entity.id}' already exists")
        self._items[entity.id] = entity
        return entity

    def get(self, entity_id: str) -> E:
        entity = self._items.get(entity_id)
        if entity is None:
            raise NotFoundError(self.entity_name, entity_id)
        return entity

    def find(self, entity_id: str) -> E | None:
        return self._items.get(entity_id)

    def update(self, entity: E) -> E:
        if entity.id not in self._items:
            raise NotFoundError(self.entity_name, entity.id)
        self._items[entity.id] = entity
        return entity

    def remove(self, entity_id: str) -> None:
        if entity_id not in self._items:
            raise NotFoundError(self.entity_name, entity_id)
        del self._items[entity_id]

    def list_all(self) -> list[E]:
        return list(self._items.values())

    def clear(self) -> None:
        self._items.clear()

    def snapshot_state(self) -> dict[str, E]:
        return copy.deepcopy(self._items)

    def restore_state(self, state: dict[str, E]) -> None:
        self._items = state
