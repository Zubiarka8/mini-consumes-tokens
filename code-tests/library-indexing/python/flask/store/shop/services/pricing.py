"""Member discounts, coupons and shipping. Amounts are integer cents."""

from .. import clock
from ..errors import CouponRejected
from ..models import Quote

SHIPPING_FEE = 495
FREE_SHIPPING_THRESHOLD = 7500


def format_money(cents: int) -> str:
    return f"{cents / 100:,.2f}"


def percent_of(cents: int, percent: int) -> int:
    return (cents * percent * 2 + 100) // 200  # round half up


def active_membership(db, user_id: int | None, at=None):
    if user_id is None:
        return None
    return db.execute(
        "SELECT p.* FROM memberships m JOIN membership_plans p ON p.id = m.plan_id "
        "WHERE m.user_id = ? AND m.expires_at > ?",
        (user_id, clock.stamp(at)),
    ).fetchone()


def check_coupon(db, code: str, user_id: int, subtotal: int, at=None):
    """Return the usable coupon row for `code` or raise CouponRejected with the reason."""
    stamp = clock.stamp(at)
    coupon = db.execute(
        "SELECT * FROM coupons WHERE code = ? COLLATE NOCASE AND is_active = 1", (code.strip(),)
    ).fetchone()
    if coupon is None:
        raise CouponRejected("This coupon code does not exist.")
    if not coupon["valid_from"] <= stamp < coupon["valid_until"]:
        raise CouponRejected("This coupon is not valid today.")
    if subtotal < coupon["min_subtotal_cents"]:
        raise CouponRejected(
            f"This coupon needs a subtotal of at least {format_money(coupon['min_subtotal_cents'])}."
        )
    if coupon["members_only"] and active_membership(db, user_id, at) is None:
        raise CouponRejected("This coupon is for premium members.")
    used = db.execute(
        "SELECT COUNT(*) AS total, SUM(user_id = ?) AS mine FROM coupon_redemptions "
        "WHERE coupon_id = ?",
        (user_id, coupon["id"]),
    ).fetchone()
    if coupon["max_redemptions"] is not None and used["total"] >= coupon["max_redemptions"]:
        raise CouponRejected("This coupon has been used up.")
    if used["mine"]:
        raise CouponRejected("You have already used this coupon.")
    return coupon


def coupon_discount(coupon, amount: int) -> int:
    if coupon["kind"] == "percent":
        return percent_of(amount, coupon["value"])
    return min(coupon["value"] * 100, amount)


def price_quote(
    db, subtotal: int, user_id: int | None, coupon=None, shipping_fee: int = SHIPPING_FEE
) -> Quote:
    plan = active_membership(db, user_id)
    member_discount = percent_of(subtotal, plan["discount_percent"]) if plan else 0
    coupon_amount = coupon_discount(coupon, subtotal - member_discount) if coupon else 0
    if (plan and plan["free_shipping"]) or subtotal >= FREE_SHIPPING_THRESHOLD or not subtotal:
        shipping_fee = 0
    return Quote(subtotal, member_discount, coupon_amount, shipping_fee)
