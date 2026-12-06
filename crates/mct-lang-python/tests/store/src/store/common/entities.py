"""Base classes for persisted domain objects."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import UTC, datetime
from typing import Any


@dataclass(kw_only=True)
class Entity:
    """Anything stored in a repository has a string identifier."""

    id: str
    created_at: datetime = field(default_factory=lambda: datetime(2026, 1, 1, tzinfo=UTC))

    def same_identity(self, other: object) -> bool:
        return isinstance(other, Entity) and other.id == self.id

    def summary(self) -> str:
        return f"{type(self).__name__}({self.id})"


@dataclass(kw_only=True)
class AuditedEntity(Entity):
    """An entity that records its last modification."""

    updated_at: datetime | None = None
    version: int = 1

    def touch(self, moment: datetime) -> None:
        self.updated_at = moment
        self.version += 1

    def changed_fields(self, changes: dict[str, Any]) -> list[str]:
        return [name for name, value in changes.items() if getattr(self, name, None) != value]
