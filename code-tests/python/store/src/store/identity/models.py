"""Identity models: permissions, roles, users and sessions.

SECURITY LIMITATIONS: this package is a demonstration. Tokens are random but
live only in memory, there is no transport security, no rate limiting beyond a
simple lockout, no password reset, no multi-factor authentication and no audit
trail. Do not reuse it to protect real data.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import datetime
from enum import Enum

from store.common.entities import Entity


class Permission(str, Enum):
    VIEW_CATALOG = "catalog.view"
    MANAGE_CATALOG = "catalog.manage"
    MANAGE_CUSTOMERS = "customers.manage"
    MANAGE_INVENTORY = "inventory.manage"
    PLACE_ORDER = "orders.place"
    MANAGE_ORDERS = "orders.manage"
    REFUND_ORDER = "orders.refund"
    VIEW_REPORTS = "reports.view"


@dataclass(frozen=True)
class Role:
    name: str
    permissions: frozenset[Permission]

    def allows(self, permission: Permission) -> bool:
        return permission in self.permissions


CUSTOMER_ROLE = Role("customer", frozenset({Permission.VIEW_CATALOG, Permission.PLACE_ORDER}))
SUPPORT_ROLE = Role(
    "support",
    CUSTOMER_ROLE.permissions | {Permission.MANAGE_CUSTOMERS, Permission.MANAGE_ORDERS},
)
MANAGER_ROLE = Role("manager", frozenset(Permission) - {Permission.PLACE_ORDER})
ADMIN_ROLE = Role("admin", frozenset(Permission))

DEFAULT_ROLES: tuple[Role, ...] = (CUSTOMER_ROLE, SUPPORT_ROLE, MANAGER_ROLE, ADMIN_ROLE)


@dataclass(kw_only=True)
class User(Entity):
    username: str
    password_hash: str
    salt: str
    role_names: set[str] = field(default_factory=lambda: {"customer"})
    customer_id: str | None = None
    active: bool = True
    failed_attempts: int = 0
    locked_until: datetime | None = None

    def is_locked(self, now: datetime) -> bool:
        return self.locked_until is not None and now < self.locked_until


@dataclass(kw_only=True)
class Session(Entity):
    token: str
    user_id: str
    expires_at: datetime
    revoked: bool = False

    def is_valid(self, now: datetime) -> bool:
        return not self.revoked and now < self.expires_at
