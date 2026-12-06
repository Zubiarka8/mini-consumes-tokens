"""Reusable input validation helpers."""

from __future__ import annotations

import re
from collections.abc import Callable
from typing import Any

from store.common.errors import ValidationError

EMAIL_PATTERN = re.compile(r"^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$")
SKU_PATTERN = re.compile(r"^[A-Z]{2,4}-\d{3,6}$")
POSTAL_PATTERN = re.compile(r"^[A-Za-z0-9 -]{3,10}$")


def require_non_empty(value: str, field_name: str) -> str:
    cleaned = value.strip()
    if not cleaned:
        raise ValidationError(f"{field_name} must not be empty")
    return cleaned


def require_positive(value: int, field_name: str) -> int:
    if value <= 0:
        raise ValidationError(f"{field_name} must be positive, got {value}")
    return value


def require_range(value: int, low: int, high: int, field_name: str) -> int:
    if not low <= value <= high:
        raise ValidationError(f"{field_name} must be between {low} and {high}")
    return value


def require_email(value: str) -> str:
    cleaned = value.strip().lower()
    if not EMAIL_PATTERN.match(cleaned):
        raise ValidationError(f"invalid email address: {value!r}")
    return cleaned


def require_sku(value: str) -> str:
    if not SKU_PATTERN.match(value):
        raise ValidationError(f"invalid SKU: {value!r}")
    return value


def validate_postal_code(value: str) -> bool:
    return bool(POSTAL_PATTERN.match(value))


class Validator:
    """Collects several checks and reports every failure at once."""

    def __init__(self) -> None:
        self._checks: list[tuple[str, Callable[[], None]]] = []

    def check(self, name: str, action: Callable[[], Any]) -> Validator:
        self._checks.append((name, action))
        return self

    def run(self) -> list[str]:
        failures: list[str] = []
        for name, action in self._checks:
            try:
                action()
            except ValidationError as error:
                failures.append(f"{name}: {error.message}")
        return failures

    def run_or_raise(self) -> None:
        failures = self.run()
        if failures:
            raise ValidationError("; ".join(failures), details={"failures": failures})
