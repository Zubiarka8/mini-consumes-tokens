"""Module-level constants shared by every package of the store."""

from __future__ import annotations

from decimal import Decimal
from typing import Final

APPLICATION_NAME: Final[str] = "store-indexing-project"
APPLICATION_VERSION: Final[str] = "1.0.0"

DEFAULT_CURRENCY: Final[str] = "EUR"
SUPPORTED_CURRENCIES: Final[tuple[str, ...]] = ("EUR", "USD", "GBP")
MONEY_PRECISION: Final[Decimal] = Decimal("0.01")

DEFAULT_PAGE_SIZE: Final[int] = 20
MAX_PAGE_SIZE: Final[int] = 100

MAX_CART_LINE_QUANTITY: Final[int] = 50
RESERVATION_TTL_MINUTES: Final[int] = 30
SESSION_TTL_MINUTES: Final[int] = 60
MAX_FAILED_LOGINS: Final[int] = 5
LOCKOUT_MINUTES: Final[int] = 15

PASSWORD_HASH_ITERATIONS: Final[int] = 20_000
PASSWORD_MIN_LENGTH: Final[int] = 8

DEFAULT_TAX_RATE: Final[Decimal] = Decimal("0.21")
RETURN_WINDOW_DAYS: Final[int] = 30

MAX_PACKAGE_WEIGHT_GRAMS: Final[int] = 20_000

# Same name as a module-level variable in ``store.edge_cases.shadowing``.
DEFAULT_LABEL: Final[str] = "store-default"
