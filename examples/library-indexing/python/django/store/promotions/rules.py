"""Pricing rules: member discounts, coupon eligibility and shipping."""

from dataclasses import dataclass
from datetime import datetime
from decimal import (
    ROUND_HALF_UP,
    Decimal,
)

from django.utils import timezone

from .models import (
    Coupon,
    Membership,
)

CENT = Decimal("0.01")
SHIPPING_FEE = Decimal("4.95")
FREE_SHIPPING_THRESHOLD = Decimal("75.00")


class CouponRejected(Exception):
    """A coupon exists but cannot be used for this cart; the message is shown to the customer."""


@dataclass(frozen=True)
class Quote:
    subtotal: Decimal
    member_discount: Decimal
    coupon_discount: Decimal
    shipping: Decimal

    @property
    def discount(self) -> Decimal:
        return self.member_discount + self.coupon_discount

    @property
    def total(self) -> Decimal:
        return self.subtotal - self.discount + self.shipping


def money(amount: Decimal) -> Decimal:
    return amount.quantize(CENT, rounding=ROUND_HALF_UP)


def active_membership(user, at: datetime | None = None) -> Membership | None:
    if not user.is_authenticated:
        return None
    membership = Membership.objects.select_related("plan").filter(user=user).first()
    return membership if membership and membership.is_active(at) else None


def check_coupon(code: str, user, subtotal: Decimal, at: datetime | None = None) -> Coupon:
    """Return the usable coupon for `code` or raise CouponRejected with the reason."""
    at = at or timezone.now()
    coupon = Coupon.objects.filter(code__iexact=code.strip(), is_active=True).first()
    if coupon is None:
        raise CouponRejected("This coupon code does not exist.")
    if not coupon.valid_from <= at < coupon.valid_until:
        raise CouponRejected("This coupon is not valid today.")
    if subtotal < coupon.min_subtotal:
        raise CouponRejected(f"This coupon needs a subtotal of at least {coupon.min_subtotal}.")
    if coupon.members_only and active_membership(user, at) is None:
        raise CouponRejected("This coupon is for premium members.")
    redemptions = coupon.redemptions.all()
    if coupon.max_redemptions is not None and redemptions.count() >= coupon.max_redemptions:
        raise CouponRejected("This coupon has been used up.")
    if coupon.once_per_customer and redemptions.filter(user=user).exists():
        raise CouponRejected("You have already used this coupon.")
    return coupon


def coupon_discount(coupon: Coupon, subtotal: Decimal) -> Decimal:
    if coupon.kind == Coupon.Kind.PERCENT:
        return money(subtotal * coupon.value / 100)
    return min(coupon.value, subtotal)


def price_quote(
    subtotal: Decimal, user, coupon: Coupon | None = None, shipping_fee: Decimal = SHIPPING_FEE
) -> Quote:
    membership = active_membership(user)
    member_discount = (
        money(subtotal * membership.plan.discount_percent / 100) if membership else Decimal("0")
    )
    remaining = subtotal - member_discount
    discount = coupon_discount(coupon, remaining) if coupon else Decimal("0")
    if (
        (membership and membership.plan.free_shipping)
        or subtotal >= FREE_SHIPPING_THRESHOLD
        or not subtotal
    ):
        shipping_fee = Decimal("0")
    return Quote(
        subtotal=subtotal,
        member_discount=member_discount,
        coupon_discount=discount,
        shipping=money(shipping_fee),
    )
