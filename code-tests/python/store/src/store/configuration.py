"""Application configuration."""

from __future__ import annotations

import os
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path

from store.constants import DEFAULT_CURRENCY


@dataclass(frozen=True)
class StoreConfiguration:
    currency: str = DEFAULT_CURRENCY
    country: str = "ES"
    data_file: Path | None = None
    notification_file: Path | None = None
    seed_sample_data: bool = True

    def with_data_file(self, path: Path) -> StoreConfiguration:
        return StoreConfiguration(self.currency, self.country, path, self.notification_file,
                                  self.seed_sample_data)


def load_configuration(environment: Mapping[str, str] | None = None) -> StoreConfiguration:
    """Read ``STORE_*`` variables; unset variables keep their defaults."""
    env = os.environ if environment is None else environment
    data_file = env.get("STORE_DATA_FILE")
    notification_file = env.get("STORE_NOTIFICATION_FILE")
    return StoreConfiguration(
        currency=env.get("STORE_CURRENCY", DEFAULT_CURRENCY),
        country=env.get("STORE_COUNTRY", "ES"),
        data_file=Path(data_file) if data_file else None,
        notification_file=Path(notification_file) if notification_file else None,
        seed_sample_data=env.get("STORE_SEED", "1") != "0",
    )
