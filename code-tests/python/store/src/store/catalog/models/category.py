"""Product categories forming a tree."""

from __future__ import annotations

from dataclasses import dataclass

from store.common.entities import Entity


@dataclass(kw_only=True)
class Category(Entity):
    name: str
    slug: str
    parent_id: str | None = None

    @property
    def is_root(self) -> bool:
        return self.parent_id is None

    def display_name(self) -> str:
        return self.name.title()
