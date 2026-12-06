"""Session login, the logged-in user on `g`, and a `login_required` decorator."""
import functools

from flask import Blueprint, flash, g, redirect, render_template, request, session, url_for

from .db import get_db
from .repository import UserRepository
from .security import check_password

bp = Blueprint("auth", __name__, url_prefix="/auth")


def login_required(view):
    @functools.wraps(view)
    def wrapped_view(**kwargs):
        if g.user is None:
            return redirect(url_for("auth.login", next=request.path))
        return view(**kwargs)

    return wrapped_view


@bp.before_app_request
def load_logged_in_user():
    user_id = session.get("user_id")
    g.user = None if user_id is None else UserRepository(get_db()).by_id(user_id)


@bp.route("/login", methods=("GET", "POST"))
def login():
    if request.method == "POST":
        user = UserRepository(get_db()).by_username(request.form["username"])
        if user is None or not check_password(user["password"], request.form["password"]):
            flash("Incorrect username or password.")
        else:
            session.clear()
            session["user_id"] = user["id"]
            return redirect(request.args.get("next") or url_for("catalog.index"))
    return render_template("auth/login.html")


@bp.post("/logout")
def logout():
    session.clear()
    return redirect(url_for("catalog.index"))
