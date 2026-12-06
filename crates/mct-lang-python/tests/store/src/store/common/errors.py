"""Exception hierarchy used across the store."""

from __future__ import annotations

from typing import Any


class StoreError(Exception):
    """Base class for every error raised by the store."""

    code: str = "store_error"

    def __init__(self, message: str, *, details: dict[str, Any] | None = None) -> None:
        super().__init__(message)
        self.message = message
        self.details = details or {}

    def __str__(self) -> str:
        return f"[{self.code}] {self.message}"


class ValidationError(StoreError):
    code = "validation_error"


class NotFoundError(StoreError):
    code = "not_found"

    def __init__(self, entity: str, identifier: str) -> None:
        super().__init__(f"{entity} '{identifier}' was not found", details={"entity": entity})
        self.entity = entity
        self.identifier = identifier


class ConflictError(StoreError):
    code = "conflict"


class InvalidStateError(StoreError):
    code = "invalid_state"


class AuthenticationError(StoreError):
    code = "authentication_failed"


class PermissionDeniedError(StoreError):
    code = "permission_denied"


class InsufficientStockError(StoreError):
    code = "insufficient_stock"

    def __init__(self, sku: str, requested: int, available: int) -> None:
        super().__init__(
            f"SKU {sku}: requested {requested}, available {available}",
            details={"sku": sku, "requested": requested, "available": available},
        )
        self.sku = sku
        self.requested = requested
        self.available = available


class PaymentDeclinedError(StoreError):
    code = "payment_declined"


class PersistenceError(StoreError):
    code = "persistence_error"
