"""Request helpers shared by the blueprints: session user, access control, CSRF, error replies."""

import secrets
from functools import wraps
from urllib.parse import urlsplit

from flask import abort, g, jsonify, redirect, render_template, request, session, url_for

from .db import get_db
from .services import GuestCart, UserCart, get_user


def current_user():
    if "user" not in g:
        user_id = session.get("user_id")
        g.user = get_user(get_db(), user_id) if user_id else None
    return g.user


def active_cart():
    user = current_user()
    return UserCart(get_db(), user.id) if user else GuestCart(session)


def login_required(view):
    @wraps(view)
    def wrapper(*args, **kwargs):
        if current_user() is None:
            return redirect(url_for("accounts.login", next=request.full_path.rstrip("?")))
        return view(*args, **kwargs)

    return wrapper


def role_required(*roles):
    def decorator(view):
        @wraps(view)
        @login_required
        def wrapper(*args, **kwargs):
            if current_user().role not in roles:
                abort(403)
            return view(*args, **kwargs)

        return wrapper

    return decorator


def safe_next(target: str | None) -> str:
    """Only local paths: an absolute or scheme-relative URL would be an open redirect.
    Backslashes are refused because browsers read them as slashes."""
    target = target or ""
    parts = urlsplit(target)
    local = target.startswith("/") and not target.startswith("//") and "\\" not in target
    if local and not parts.netloc:
        return target
    return url_for("products.product_list")


def csrf_token() -> str:
    if "csrf" not in session:
        session["csrf"] = secrets.token_hex(16)
    return session["csrf"]


def check_csrf() -> None:
    if request.method == "POST":
        sent = request.form.get("csrf_token") or request.headers.get("X-CSRF-Token", "")
        expected = session.get("csrf", "")
        if not expected or not secrets.compare_digest(sent, expected):
            abort(400, "Your session expired. Reload the page and try again.")


def wants_json() -> bool:
    return request.is_json or request.accept_mimetypes.best == "application/json"


def invalid(template: str, errors: dict, status: int = 422, **context):
    """A rejected submission: per-field messages, nothing written. JSON clients get the same map."""
    if wants_json():
        return jsonify(errors=errors), status
    return render_template(template, errors=errors, values=request.form, **context), status


def flash_message(text: str, kind: str = "success") -> None:
    session["status"] = {"text": text, "kind": kind}
