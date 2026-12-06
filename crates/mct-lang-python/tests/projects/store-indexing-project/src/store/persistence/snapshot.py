"""Save and restore groups of repositories through codecs."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from store.persistence.codecs import EntityCodec
from store.persistence.json_store import JsonFileStore
from store.persistence.repository import InMemoryRepository


@dataclass
class Binding:
    """Associates a named collection with its repository and codec."""

    name: str
    repository: InMemoryRepository[Any]
    codec: EntityCodec[Any]


class SnapshotManager:
    def __init__(self, store: JsonFileStore) -> None:
        self._store = store
        self._bindings: list[Binding] = []

    def bind(self, name: str, repository: InMemoryRepository[Any], codec: EntityCodec[Any]) -> None:
        self._bindings.append(Binding(name, repository, codec))

    def save(self) -> int:
        collections = {
            binding.name: [binding.codec.encode(entity) for entity in binding.repository.list_all()]
            for binding in self._bindings
        }
        return self._store.save(collections)

    def restore(self) -> int:
        collections = self._store.load()
        restored = 0
        for binding in self._bindings:
            binding.repository.clear()
            for record in collections.get(binding.name, []):
                binding.repository.add(binding.codec.decode(record))
                restored += 1
        return restored

    @property
    def collection_names(self) -> list[str]:
        return [binding.name for binding in self._bindings]
