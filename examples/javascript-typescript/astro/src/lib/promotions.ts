import { insertId, transaction, type Database } from "./db.ts";
import { NotFoundError, ValidationError } from "./errors.ts";
import { formatPrice, percentOf } from "./money.ts";
import { gateway as defaultGateway, type PaymentGateway } from "./payments.ts";
import type { Coupon, Plan, Quote, User } from "./types.ts";

export const SHIPPING_FEE = 495;

export function listPlans(db: Database): Plan[] {
  return (
    db
      .prepare(
        `
          SELECT id,
            code,
            name,
            price_cents AS priceCents,
            discount_percent AS discountPercent,
            free_shipping AS freeShipping
          FROM plans
          ORDER BY price_cents
        `,
      )
      .all() as unknown as Plan[]
  ).map((plan) => ({ ...plan, freeShipping: Boolean(plan.freeShipping) }));
}

export function membershipPlan(
  db: Database,
  userId: number | null,
): Plan | null {
  if (userId === null) return null;
  const plan = db
    .prepare(
      `
        SELECT p.id,
          p.code,
          p.name,
          p.price_cents AS priceCents,
          p.discount_percent AS discountPercent,
          p.free_shipping AS freeShipping
        FROM memberships m
        JOIN plans p ON p.id = m.plan_id
        WHERE m.user_id = ?
      `,
    )
    .get(userId) as Plan | undefined;
  return plan ? { ...plan, freeShipping: Boolean(plan.freeShipping) } : null;
}

export function joinPlan(
  db: Database,
  user: User,
  code: string,
  cardNumber: string,
  gateway: PaymentGateway = defaultGateway,
  at: Date = new Date(),
): Plan {
  const plan = listPlans(db).find((candidate) => candidate.code === code);
  if (!plan) throw new NotFoundError("Unknown membership plan.");
  if (membershipPlan(db, user.id)?.code === code)
    throw new ValidationError(`You already have the ${plan.name} plan.`);
  return transaction(db, () => {
    db.prepare(
      `
        INSERT INTO memberships (user_id, plan_id, started_at, payment_ref)
        VALUES (?, ?, ?, 'pending')
        ON CONFLICT (user_id) DO UPDATE
        SET plan_id = excluded.plan_id,
          started_at = excluded.started_at
      `,
    ).run(user.id, plan.id, at.toISOString());
    const charge = gateway.charge(plan.priceCents, cardNumber, `M${user.id}`);
    db.prepare("UPDATE memberships SET payment_ref = ? WHERE user_id = ?").run(
      charge.ref,
      user.id,
    );
    return plan;
  });
}

export function findCoupon(db: Database, code: string): Coupon | null {
  const row = db
    .prepare(
      `
        SELECT code,
          kind,
          amount,
          starts_at AS startsAt,
          ends_at AS endsAt,
          min_subtotal_cents AS minSubtotalCents,
          members_only AS membersOnly,
          usage_limit AS usageLimit,
          used_count AS usedCount
        FROM coupons
        WHERE code = ?
      `,
    )
    .get(code.trim().toUpperCase()) as Coupon | undefined;
  return row ? { ...row, membersOnly: Boolean(row.membersOnly) } : null;
}

// Returns the coupon or throws with the message for the first rule it breaks.
export function validateCoupon(
  db: Database,
  code: string,
  userId: number,
  subtotalCents: number,
  plan: Plan | null,
  at: Date = new Date(),
): Coupon {
  const coupon = findCoupon(db, code);
  if (!coupon)
    throw new ValidationError(
      `Coupon ${code.trim().toUpperCase()} does not exist.`,
    );
  const now = at.toISOString();
  if (now < coupon.startsAt)
    throw new ValidationError(`Coupon ${coupon.code} is not valid yet.`);
  if (now >= coupon.endsAt)
    throw new ValidationError(`Coupon ${coupon.code} has expired.`);
  if (subtotalCents < coupon.minSubtotalCents) {
    throw new ValidationError(
      `Coupon ${coupon.code} needs a subtotal of at least ${formatPrice(coupon.minSubtotalCents)}.`,
    );
  }
  if (coupon.membersOnly && !plan)
    throw new ValidationError(`Coupon ${coupon.code} is for members only.`);
  if (coupon.usageLimit !== null && coupon.usedCount >= coupon.usageLimit)
    throw new ValidationError(`Coupon ${coupon.code} has been used up.`);
  if (
    db
      .prepare(
        `
          SELECT 1
          FROM coupon_redemptions
          WHERE coupon_code = ? AND user_id = ?
        `,
      )
      .get(coupon.code, userId)
  ) {
    throw new ValidationError(`You have already used coupon ${coupon.code}.`);
  }
  return coupon;
}

export function priceQuote(
  subtotalCents: number,
  plan: Plan | null,
  coupon: Coupon | null = null,
  shippingFee: number = SHIPPING_FEE,
): Quote {
  const memberDiscountCents = plan
    ? percentOf(subtotalCents, plan.discountPercent)
    : 0;
  const base = subtotalCents - memberDiscountCents;
  const couponDiscountCents = !coupon
    ? 0
    : coupon.kind === "percent"
      ? percentOf(base, coupon.amount)
      : Math.min(coupon.amount, base);
  const shippingCents =
    plan?.freeShipping || subtotalCents === 0 ? 0 : shippingFee;
  return {
    subtotalCents,
    memberDiscountCents,
    couponDiscountCents,
    shippingCents,
    totalCents: base - couponDiscountCents + shippingCents,
  };
}

export function redeemCoupon(
  db: Database,
  code: string,
  userId: number,
  orderId: number,
): number {
  db.prepare(
    "UPDATE coupons SET used_count = used_count + 1 WHERE code = ?",
  ).run(code);
  return insertId(
    db
      .prepare(
        `
          INSERT INTO coupon_redemptions (coupon_code, user_id, order_id)
          VALUES (?, ?, ?)
        `,
      )
      .run(code, userId, orderId),
  );
}
