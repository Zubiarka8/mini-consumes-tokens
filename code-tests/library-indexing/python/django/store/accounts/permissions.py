"""Role and ownership checks shared by every app."""

from functools import wraps
from typing import Callable

from django.core.exceptions import PermissionDenied
from django.db.models import Model
from django.shortcuts import get_object_or_404

from .models import (
    STAFF_ROLES,
    Profile,
    Role,
)


def role_of(user) -> str | None:
    if not user.is_authenticated:
        return None
    if user.is_superuser:
        return Role.MANAGER
    profile, _ = Profile.objects.get_or_create(user=user)
    return profile.role


def has_role(user, *roles: str) -> bool:
    return role_of(user) in roles


def is_staff_member(user) -> bool:
    return role_of(user) in STAFF_ROLES


def role_required(*roles: str) -> Callable:
    """View decorator: anonymous users go to login, wrong roles get 403."""

    def decorator(view: Callable) -> Callable:
        @wraps(view)
        def wrapper(request, *args, **kwargs):
            if not request.user.is_authenticated:
                from django.contrib.auth.views import redirect_to_login

                return redirect_to_login(request.get_full_path())
            if not has_role(request.user, *roles):
                raise PermissionDenied("Your role cannot perform this action.")
            return view(request, *args, **kwargs)

        return wrapper

    return decorator


def get_owned_or_404(model: type[Model], user, staff_can_view: bool = True, **lookup) -> Model:
    """Return `model` matching `lookup` if `user` owns it, or a staff role may see it."""
    obj = get_object_or_404(model, **lookup)
    if obj.user_id == user.pk or (staff_can_view and is_staff_member(user)):
        return obj
    raise PermissionDenied("This record belongs to another customer.")
