from datetime import timedelta

from flask import Blueprint, redirect, render_template, request, url_for

from .. import clock
from ..db import get_db, transaction
from ..errors import StoreError
from ..services import payments
from ..services.pricing import active_membership
from ..validation import card_error
from ..web import current_user, flash_message, invalid, login_required

membership = Blueprint("membership", __name__, template_folder="../templates")


def plans_page(errors: dict | None = None, status: int = 200):
    db = get_db()
    plans = db.execute("SELECT * FROM membership_plans ORDER BY monthly_fee_cents").fetchall()
    user = current_user()
    context = {"plans": plans, "current": active_membership(db, user.id if user else None)}
    if errors:
        return invalid("membership/plans.html", errors, status, **context)
    return render_template("membership/plans.html", errors={}, values={}, **context)


@membership.get("/membership")
def plans():
    return plans_page()


@membership.post("/membership")
@login_required
def join():
    db, form = get_db(), request.form
    plan = db.execute(
        "SELECT * FROM membership_plans WHERE code = ?", (form.get("plan", ""),)
    ).fetchone()
    errors = {}
    if plan is None:
        errors["plan"] = "Choose a plan."
    if card_error(form.get("card_number", "")):
        errors["card_number"] = card_error(form.get("card_number", ""))
    if errors:
        return plans_page(errors, 422)
    try:
        with transaction():
            key = f"membership-{current_user().id}-{plan['code']}-{clock.stamp()}"
            reference = payments.gateway.charge(form["card_number"], plan["monthly_fee_cents"], key)
            expires = clock.stamp(clock.now() + timedelta(days=30))
            db.execute(
                "INSERT INTO memberships VALUES (?, ?, ?, ?) ON CONFLICT(user_id) DO UPDATE SET "
                "plan_id = excluded.plan_id, expires_at = excluded.expires_at, "
                "payment_reference = excluded.payment_reference",
                (current_user().id, plan["id"], expires, reference),
            )
    except StoreError as error:
        return plans_page({error.field or "form": error.message}, error.status)
    flash_message(f"You are now a {plan['name']} member.")
    return redirect(url_for("membership.plans"))
