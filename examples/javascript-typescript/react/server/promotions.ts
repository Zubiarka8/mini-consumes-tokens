import {
  all,
  HttpError,
  iso,
  one,
  run,
  transaction,
  type Database,
  type Row,
} from "./db.ts";
import type { User } from "./accounts.ts";
import {
  gateway as defaultGateway,
  type SimulatedGateway,
} from "./payments.ts";

export const SHIPPING_CENTS = 495;
export const FREE_SHIPPING_FROM_CENTS = 5000;

export function listPlans(db: Database): Row[] {
  return all(db, "SELECT * FROM plans ORDER BY fee_cents");
}

export function activeMembership(
  db: Database,
  user: User | null,
  at = new Date(),
): Row | null {
  if (!user) return null;
  return (
    one(
      db,
      `
        SELECT memberships.*,
          plans.name,
          plans.discount_percent,
          plans.free_shipping
        FROM memberships
        JOIN plans ON plans.code = memberships.plan_code
        WHERE user_id = ? AND started_at <= ? AND expires_at > ?
      `,
      user.id,
      iso(at),
      iso(at),
    ) ?? null
  );
}

export function joinPlan(
  db: Database,
  user: User,
  planCode: string,
  cardNumber: string,
  gateway: SimulatedGateway = defaultGateway,
  at = new Date(),
): Row {
  const plan = one(db, "SELECT * FROM plans WHERE code = ?", planCode);
  if (!plan) throw new HttpError(404, "Membership plan not found.");
  if (activeMembership(db, user, at))
    throw new HttpError(409, "You already have an active membership.");
  const reference = gateway.charge(
    cardNumber,
    plan.fee_cents,
    `${plan.name} membership`,
  );
  const expires = new Date(at.getTime() + 30 * 86_400_000);
  db.prepare(
    `
      INSERT OR REPLACE INTO memberships (
        user_id, plan_code, started_at, expires_at, payment_reference
      )
      VALUES (?, ?, ?, ?, ?)
    `,
  ).run(user.id, planCode, iso(at), iso(expires), reference);
  return activeMembership(db, user, at) as Row;
}

/** Each rejection has its own message so the customer knows what to fix. */
export function validateCoupon(
  db: Database,
  code: string,
  user: User | null,
  subtotalCents: number,
  at = new Date(),
): Row {
  const coupon = one(
    db,
    "SELECT * FROM coupons WHERE code = ?",
    code.trim().toUpperCase(),
  );
  if (!coupon) throw new HttpError(400, "That coupon code does not exist.");
  if (iso(at) < coupon.valid_from)
    throw new HttpError(400, "That coupon is not valid yet.");
  if (iso(at) >= coupon.valid_until)
    throw new HttpError(400, "That coupon has expired.");
  if (subtotalCents < coupon.min_subtotal_cents) {
    throw new HttpError(
      400,
      `That coupon needs a subtotal of at least ${(coupon.min_subtotal_cents / 100).toFixed(2)}.`,
    );
  }
  if (coupon.members_only && !activeMembership(db, user, at))
    throw new HttpError(400, "That coupon is for members only.");
  if (coupon.usage_limit !== null && coupon.used_count >= coupon.usage_limit) {
    throw new HttpError(400, "That coupon has reached its usage limit.");
  }
  if (
    user &&
    one(
      db,
      `
        SELECT 1
        FROM coupon_redemptions
        WHERE coupon_code = ? AND user_id = ?
      `,
      coupon.code,
      user.id,
    )
  ) {
    throw new HttpError(400, "You have already used that coupon.");
  }
  return coupon;
}

export interface Quote {
  subtotalCents: number;
  memberDiscountCents: number;
  couponDiscountCents: number;
  discountCents: number;
  shippingCents: number;
  totalCents: number;
  couponCode: string | null;
}

/** Member discount first, then the coupon on what is left; shipping is never discounted. */
export function priceCart(
  db: Database,
  user: User | null,
  subtotalCents: number,
  couponCode = "",
  at = new Date(),
): Quote {
  const membership = activeMembership(db, user, at);
  const memberDiscountCents = membership
    ? Math.round((subtotalCents * membership.discount_percent) / 100)
    : 0;
  const coupon = couponCode.trim()
    ? validateCoupon(db, couponCode, user, subtotalCents, at)
    : null;
  const remaining = subtotalCents - memberDiscountCents;
  const couponDiscountCents = !coupon
    ? 0
    : Math.min(
        remaining,
        coupon.kind === "percent"
          ? Math.round((remaining * coupon.value) / 100)
          : coupon.value * 100,
      );
  const discountCents = memberDiscountCents + couponDiscountCents;
  const free =
    Boolean(membership?.free_shipping) ||
    subtotalCents - discountCents >= FREE_SHIPPING_FROM_CENTS;
  const shippingCents = subtotalCents === 0 || free ? 0 : SHIPPING_CENTS;
  return {
    subtotalCents,
    memberDiscountCents,
    couponDiscountCents,
    discountCents,
    shippingCents,
    totalCents: subtotalCents - discountCents + shippingCents,
    couponCode: coupon?.code ?? null,
  };
}

export function redeemCoupon(
  db: Database,
  code: string,
  user: User,
  orderId: number,
): void {
  transaction(db, () => {
    db.prepare(
      "UPDATE coupons SET used_count = used_count + 1 WHERE code = ?",
    ).run(code);
    run(
      db,
      `
        INSERT INTO coupon_redemptions (coupon_code, user_id, order_id)
        VALUES (?, ?, ?)
      `,
      code,
      user.id,
      orderId,
    );
  });
}
