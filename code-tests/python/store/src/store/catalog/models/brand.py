"""Product brands."""

from __future__ import annotations

from dataclasses import dataclass

from store.common.entities import Entity


@dataclass(kw_only=True)
class Brand(Entity):
    name: str
    country: str = "ES"
    website: str = ""

    def display_name(self) -> str:
        return f"{self.name} ({self.country})"
