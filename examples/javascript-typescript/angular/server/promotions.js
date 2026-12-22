import _ from "underscore";
import { percentOf } from "../shared/money.js";
import { requireRole, requireUser } from "./accounts.js";
import { nowIso, transaction } from "./db.js";
import { NotFound, ValidationError } from "./errors.js";
import { couponError } from "../shared/validation.js";
import { charge } from "./payments.js";

export const SHIPPING_CENTS = 495;
export const FREE_SHIPPING_FROM_CENTS = 5000;
const MEMBERSHIP_DAYS = 30;

export function listPlans(db) {
  return db
    .prepare(
      `
        SELECT code,
          name,
          monthly_fee_cents,
          discount_percent,
          free_shipping
        FROM plans ORDER
      ` + "BY monthly_fee_cents",
    )
    .all()
    .map((plan) => ({ ...plan, free_shipping: Boolean(plan.free_shipping) }));
}

export function activeMembership(db, user, now = new Date()) {
  if (!user) return null;
  const row = db
    .prepare(
      `
        SELECT plans.code,
          plans.name,
          plans.discount_percent,
          plans.free_shipping,
          memberships.expires_at
        FROM memberships
        JOIN plans ON plans.id = memberships.plan_id
        WHERE user_id = ? AND expires_at > ?
      `,
    )
    .get(user.id, nowIso(now));
  return row ? { ...row, free_shipping: Boolean(row.free_shipping) } : null;
}

export function joinPlan(db, user, planCode, cardNumber, now = new Date()) {
  requireUser(user);
  const plan = db.prepare("SELECT * FROM plans WHERE code = ?").get(planCode);
  if (!plan) throw new NotFound("Membership plan not found.");
  return transaction(db, () => {
    const reference = charge(
      db,
      cardNumber,
      plan.monthly_fee_cents,
      `Membership ${plan.code} for user ${user.id}`,
    );
    const expires = new Date(now.getTime() + MEMBERSHIP_DAYS * 86_400_000);
    db.prepare(
      `
        INSERT INTO memberships (user_id, plan_id, started_at, expires_at, payment_reference)
        VALUES (?, ?, ?, ?, ?)
        ON CONFLICT (user_id) DO UPDATE
        SET plan_id = excluded.plan_id,
          started_at = excluded.started_at,
          expires_at = excluded.expires_at,
          payment_reference = excluded.payment_reference
      `,
    ).run(user.id, plan.id, nowIso(now), nowIso(expires), reference);
    return activeMembership(db, user, now);
  });
}

// Each rejection names its own reason so the cart can show it next to the coupon field.
export function validateCoupon(
  db,
  code,
  user,
  subtotalCents,
  now = new Date(),
) {
  if (couponError(code)) throw new ValidationError(couponError(code));
  const coupon = db
    .prepare("SELECT * FROM coupons WHERE code = ?")
    .get(String(code ?? "").trim());
  if (!coupon) throw new ValidationError("This coupon code does not exist.");
  const at = nowIso(now);
  if (at < coupon.valid_from)
    throw new ValidationError("This coupon is not valid yet.");
  if (at > coupon.valid_until)
    throw new ValidationError("This coupon has expired.");
  if (subtotalCents < coupon.min_subtotal_cents) {
    throw new ValidationError(
      `This coupon needs a subtotal of at least ${coupon.min_subtotal_cents / 100} EUR.`,
    );
  }
  if (coupon.members_only && !activeMembership(db, user, now))
    throw new ValidationError("This coupon is for members only.");
  if (coupon.usage_limit !== null && coupon.times_used >= coupon.usage_limit) {
    throw new ValidationError("This coupon has reached its usage limit.");
  }
  if (
    user &&
    db
      .prepare(
        "SELECT 1 FROM coupon_redemptions WHERE coupon_id = ? AND user_id = ?",
      )
      .get(coupon.id, user.id)
  ) {
    throw new ValidationError("You have already used this coupon.");
  }
  return coupon;
}

export function priceLines(db, lines, user, couponCode = "", now = new Date()) {
  const subtotal = _.reduce(
    lines,
    (sum, line) => sum + line.unit_price_cents * line.quantity,
    0,
  );
  const membership = activeMembership(db, user, now);
  const memberDiscount = membership
    ? percentOf(subtotal, membership.discount_percent)
    : 0;
  const coupon = couponCode
    ? validateCoupon(db, couponCode, user, subtotal, now)
    : null;
  const afterMember = subtotal - memberDiscount;
  const couponDiscount = !coupon
    ? 0
    : coupon.kind === "percent"
      ? percentOf(afterMember, coupon.value)
      : Math.min(coupon.value * 100, afterMember);
  const freeShipping =
    subtotal === 0 ||
    membership?.free_shipping ||
    subtotal >= FREE_SHIPPING_FROM_CENTS;
  const discount = memberDiscount + couponDiscount;
  const shipping = freeShipping ? 0 : SHIPPING_CENTS;
  return {
    subtotal_cents: subtotal,
    member_discount_cents: memberDiscount,
    coupon_discount_cents: couponDiscount,
    discount_cents: discount,
    shipping_cents: shipping,
    total_cents: subtotal - discount + shipping,
    coupon: coupon && { id: coupon.id, code: coupon.code },
    membership,
  };
}

export function listCoupons(db, user) {
  requireRole(user, "manager");
  return db
    .prepare(
      `
        SELECT code,
          kind,
          value,
          min_subtotal_cents,
          members_only,
          valid_from,
          valid_until,
      ` + "usage_limit, times_used FROM coupons ORDER BY code",
    )
    .all();
}
