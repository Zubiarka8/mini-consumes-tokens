from flask import Blueprint, redirect, render_template, request, session, url_for

from ..db import get_db, transaction
from ..errors import StoreError
from ..services import GuestCart, UserCart, authenticate, create_user, merge_guest_cart
from ..services.accounts import GENERIC_LOGIN_ERROR, add_address, make_default, set_password
from ..validation import email_error, password_error, required
from ..web import current_user, flash_message, invalid, login_required, safe_next

accounts = Blueprint("accounts", __name__, template_folder="../templates")


@accounts.before_app_request
def load_logged_in_user() -> None:
    """Resolve the session user once, before any view or template asks for it."""
    current_user()


def start_session(user_id: int) -> None:
    """Fresh session on login (fixation), keeping the guest cart so it can be merged."""
    guest, csrf = dict(session.get("cart", {})), session.get("csrf")
    session.clear()
    if csrf:
        session["csrf"] = csrf  # keeps forms open in other tabs valid; the cookie is signed
    session["user_id"] = user_id
    if guest:
        merge_guest_cart(get_db(), GuestCart({"cart": guest}), UserCart(get_db(), user_id))


@accounts.route("/register", methods=["GET", "POST"])
def register():
    if request.method == "GET":
        return render_template("accounts/register.html", errors={}, values={})
    form = request.form
    errors = {
        "name": required(form.get("name", ""), "your name"),
        "email": email_error(form.get("email", "").strip()),
        "password": password_error(form.get("password", "")),
    }
    if not errors["password"] and form.get("password") != form.get("password2", ""):
        errors["password2"] = "The two passwords do not match."
    errors = {field: message for field, message in errors.items() if message}
    if not errors:
        try:
            with transaction():
                user_id = create_user(get_db(), form["email"], form["name"], form["password"])
        except StoreError as error:
            errors = {error.field or "form": error.message}
    if errors:
        return invalid("accounts/register.html", errors)
    start_session(user_id)
    flash_message("Welcome! Your account is ready.")
    return redirect(url_for("products.product_list"))


@accounts.route("/login", methods=["GET", "POST"])
def login():
    target = request.values.get("next", "")
    if request.method == "GET":
        return render_template("accounts/login.html", errors={}, values={}, next=target)
    email, password = request.form.get("email", "").strip(), request.form.get("password", "")
    errors = {"email": email_error(email)}
    if not password:
        errors["password"] = "Enter your password."
    errors = {field: message for field, message in errors.items() if message}
    if not errors:
        user = authenticate(get_db(), email, password)
        if user is None:
            # One message for unknown account and wrong password; the password field is cleared.
            errors = {"form": GENERIC_LOGIN_ERROR}
        else:
            start_session(user.id)
            return redirect(safe_next(target))
    return invalid("accounts/login.html", errors, next=target)


@accounts.post("/logout")
def logout():
    session.clear()
    return redirect(url_for("products.product_list"))


@accounts.get("/account")
@login_required
def profile():
    rows = (
        get_db()
        .execute(
            "SELECT * FROM addresses WHERE user_id = ? ORDER BY is_default DESC, id",
            (current_user().id,),
        )
        .fetchall()
    )
    return render_template("accounts/profile.html", addresses=rows, errors={}, values={})


def profile_page(errors: dict, status: int = 422):
    rows = (
        get_db()
        .execute(
            "SELECT * FROM addresses WHERE user_id = ? ORDER BY is_default DESC, id",
            (current_user().id,),
        )
        .fetchall()
    )
    return invalid("accounts/profile.html", errors, status, addresses=rows)


@accounts.post("/account/addresses")
@login_required
def new_address():
    form = request.form
    fields = {
        "label": "a label",
        "full_name": "the full name",
        "line1": "the street address",
        "city": "the city",
        "postal_code": "the postal code",
        "country": "the country",
    }
    errors = {name: required(form.get(name, ""), text, 80) for name, text in fields.items()}
    errors = {name: message for name, message in errors.items() if message}
    if errors:
        return profile_page(errors)
    with transaction():
        add_address(get_db(), current_user().id, *(form[name].strip() for name in fields))
    flash_message("Address added.")
    return redirect(url_for("accounts.profile"))


@accounts.post("/account/addresses/<int:address_id>/default")
@login_required
def default_address(address_id):
    try:
        with transaction():
            make_default(get_db(), current_user().id, address_id)
    except StoreError as error:
        return profile_page({"form": error.message}, 404)
    flash_message("Default address updated.")
    return redirect(url_for("accounts.profile"))


@accounts.post("/account/password")
@login_required
def change_password():
    form = request.form
    errors = {"password": password_error(form.get("password", ""))}
    if not errors["password"] and form.get("password") != form.get("password2", ""):
        errors["password2"] = "The two passwords do not match."
    errors = {field: message for field, message in errors.items() if message}
    if errors:
        return profile_page(errors)
    with transaction():
        set_password(get_db(), current_user().id, form["password"])
    flash_message("Password changed.")
    return redirect(url_for("accounts.profile"))
