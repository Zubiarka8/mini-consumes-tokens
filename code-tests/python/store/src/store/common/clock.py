"""Time sources, replaceable in tests."""

from __future__ import annotations

from abc import ABC, abstractmethod
from datetime import UTC, datetime, timedelta


class Clock(ABC):
    """Abstract source of the current time."""

    @abstractmethod
    def now(self) -> datetime:
        """Return the current timestamp."""

    def today(self) -> datetime:
        current = self.now()
        return current.replace(hour=0, minute=0, second=0, microsecond=0)

    def after(self, **delta: float) -> datetime:
        return self.now() + timedelta(**delta)


class SystemClock(Clock):
    def now(self) -> datetime:
        return datetime.now(UTC)


class FixedClock(Clock):
    """A clock that only moves when told to."""

    def __init__(self, start: datetime | None = None) -> None:
        self._current = start or datetime(2026, 1, 15, 9, 0, tzinfo=UTC)

    def now(self) -> datetime:
        return self._current

    def advance(self, **delta: float) -> datetime:
        self._current = self._current + timedelta(**delta)
        return self._current

    def set(self, moment: datetime) -> None:
        self._current = moment
