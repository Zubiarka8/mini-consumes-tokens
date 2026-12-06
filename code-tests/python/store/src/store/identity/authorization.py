"""Role-based authorization."""

from __future__ import annotations

import functools
from collections.abc import Callable
from typing import Any, TypeVar

from store.common.errors import PermissionDeniedError
from store.identity.models import DEFAULT_ROLES, Permission, Role, User

F = TypeVar("F", bound=Callable[..., Any])


class AuthorizationService:
    def __init__(self, roles: tuple[Role, ...] = DEFAULT_ROLES) -> None:
        self._roles = {role.name: role for role in roles}

    def permissions_of(self, user: User) -> frozenset[Permission]:
        granted: set[Permission] = set()
        for role_name in user.role_names:
            role = self._roles.get(role_name)
            if role is not None:
                granted |= role.permissions
        return frozenset(granted)

    def has_permission(self, user: User, permission: Permission) -> bool:
        return user.active and permission in self.permissions_of(user)

    def require(self, user: User, permission: Permission) -> None:
        if not self.has_permission(user, permission):
            raise PermissionDeniedError(
                f"user {user.username} lacks permission {permission.value}",
                details={"permission": permission.value},
            )

    def role_names(self) -> list[str]:
        return sorted(self._roles)


def requires(permission: Permission) -> Callable[[F], F]:
    """Decorate a method of an object exposing ``authorization``.

    The decorated method must receive the acting ``User`` as keyword ``actor``.
    """

    def decorator(function: F) -> F:
        @functools.wraps(function)
        def wrapper(self: Any, *args: Any, actor: User, **kwargs: Any) -> Any:
            self.authorization.require(actor, permission)
            return function(self, *args, **kwargs)

        return wrapper  # type: ignore[return-value]

    return decorator
