"""JSON file persistence, kept apart from business rules."""

from __future__ import annotations

import dataclasses
import json
from datetime import datetime
from decimal import Decimal
from enum import Enum
from pathlib import Path
from typing import Any

from store.common.errors import PersistenceError


class StoreJsonEncoder(json.JSONEncoder):
    """Encode the value types used by the domain models."""

    def default(self, o: Any) -> Any:
        if isinstance(o, Decimal):
            return str(o)
        if isinstance(o, datetime):
            return o.isoformat()
        if isinstance(o, Enum):
            return o.value
        if isinstance(o, (set, frozenset)):
            return sorted(o)
        if dataclasses.is_dataclass(o) and not isinstance(o, type):
            return dataclasses.asdict(o)
        return super().default(o)


class JsonFileStore:
    """Reads and writes a dictionary of named record lists."""

    def __init__(self, path: Path) -> None:
        self.path = path

    def exists(self) -> bool:
        return self.path.exists()

    def save(self, collections: dict[str, list[dict[str, Any]]]) -> int:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        text = json.dumps(collections, cls=StoreJsonEncoder, indent=2, sort_keys=True)
        temporary = self.path.with_suffix(".tmp")
        temporary.write_text(text, encoding="utf-8")
        temporary.replace(self.path)
        return sum(len(records) for records in collections.values())

    def load(self) -> dict[str, list[dict[str, Any]]]:
        if not self.exists():
            return {}
        try:
            return json.loads(self.path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as error:
            raise PersistenceError(f"corrupt store file {self.path}: {error}") from error

    def delete(self) -> None:
        self.path.unlink(missing_ok=True)
