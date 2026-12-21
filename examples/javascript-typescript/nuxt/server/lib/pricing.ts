import type { Db } from "./db.ts";
import { isoNow, transaction } from "./db.ts";
import type { User } from "./accounts.ts";
import { NotFoundError, StoreError } from "./errors.ts";
import { chargeCard } from "./payments.ts";
import { formatCents } from "./money.ts";

export const SHIPPING_CENTS = 490;

export interface Plan {
  code: string;
  name: string;
  monthly_fee_cents: number;
  discount_percent: number;
  free_shipping: number;
}

export interface Coupon {
  code: string;
  kind: "percent" | "fixed";
  value: number;
  min_subtotal_cents: number;
  members_only: number;
  valid_from: string;
  valid_until: string;
  usage_limit: number | null;
  active: number;
}

export interface QuoteLine {
  quantity: number;
  unit_price_cents: number;
}

export interface Quote {
  subtotal_cents: number;
  member_discount_cents: number;
  coupon_discount_cents: number;
  shipping_cents: number;
  total_cents: number;
  coupon_code: string | null;
  line_paid_cents: number[];
}

export function listPlans(db: Db): Plan[] {
  return db
    .prepare("SELECT * FROM plans ORDER BY monthly_fee_cents")
    .all() as unknown as Plan[];
}

export function planFor(db: Db, user: User | null): Plan | null {
  if (!user?.plan_code) return null;
  return (
    (db.prepare("SELECT * FROM plans WHERE code = ?").get(user.plan_code) as
      Plan | undefined) ?? null
  );
}

export function joinPlan(
  db: Db,
  user: User,
  planCode: string,
  card: string,
  now = new Date(),
): Plan {
  const plan = db
    .prepare("SELECT * FROM plans WHERE code = ?")
    .get(planCode) as Plan | undefined;
  if (!plan) throw new NotFoundError("Plan");
  if (user.plan_code === plan.code)
    throw new StoreError(`You are already on the ${plan.name} plan`, 409);
  return transaction(db, () => {
    db.prepare("UPDATE users SET plan_code = ? WHERE id = ?").run(
      plan.code,
      user.id,
    );
    // Charge last so a decline rolls the plan change back.
    const reference = chargeCard(
      card,
      plan.monthly_fee_cents,
      `MEM-${user.id}-${plan.code}`,
    );
    db.prepare(
      `INSERT
          INTO membership_charges (user_id, plan_code, amount_cents, reference,
          created_at)
        VALUES (?, ?, ?, ?, ?)`,
    ).run(user.id, plan.code, plan.monthly_fee_cents, reference, isoNow(now));
    return plan;
  });
}

export class CouponValidator {
  db: Db;

  constructor(db: Db) {
    this.db = db;
  }

  find(code: string): Coupon {
    const coupon = this.db
      .prepare("SELECT * FROM coupons WHERE code = ?")
      .get(code.trim().toUpperCase()) as Coupon | undefined;
    if (!coupon) throw new StoreError("Coupon code not found", 404, "coupon");
    return coupon;
  }

  validate(
    code: string,
    user: User | null,
    subtotalCents: number,
    now = new Date(),
  ): Coupon {
    const coupon = this.find(code);
    const at = isoNow(now);
    if (!coupon.active)
      throw new StoreError("This coupon is no longer active", 400, "coupon");
    if (at < coupon.valid_from)
      throw new StoreError("This coupon is not valid yet", 400, "coupon");
    if (at > coupon.valid_until)
      throw new StoreError("This coupon has expired", 400, "coupon");
    if (subtotalCents < coupon.min_subtotal_cents) {
      throw new StoreError(
        `This coupon needs a subtotal of at least ${formatCents(coupon.min_subtotal_cents)}`,
        400,
        "coupon",
      );
    }
    if (coupon.members_only && !user?.plan_code)
      throw new StoreError("This coupon is for members only", 400, "coupon");
    const used = (
      this.db
        .prepare(
          "SELECT COUNT(*) AS n FROM coupon_redemptions WHERE coupon_code = ?",
        )
        .get(coupon.code) as { n: number }
    ).n;
    if (coupon.usage_limit !== null && used >= coupon.usage_limit)
      throw new StoreError(
        "This coupon has reached its usage limit",
        400,
        "coupon",
      );
    if (
      user &&
      this.db
        .prepare(
          "SELECT 1 FROM coupon_redemptions WHERE coupon_code = ? AND user_id = ?",
        )
        .get(coupon.code, user.id)
    ) {
      throw new StoreError("You have already used this coupon", 400, "coupon");
    }
    return coupon;
  }
}

export function couponDiscount(coupon: Coupon, subtotalCents: number): number {
  const amount =
    coupon.kind === "percent"
      ? Math.round((subtotalCents * coupon.value) / 100)
      : coupon.value;
  return Math.min(amount, subtotalCents);
}

// Spreads a discount over lines pro rata to their amounts; the last line takes
// the rounding remainder.
export function allocate(amounts: number[], discount: number): number[] {
  const total = amounts.reduce((sum, amount) => sum + amount, 0);
  if (total === 0) return amounts.map(() => 0);
  let left = discount;
  return amounts.map((amount, index) => {
    const share =
      index === amounts.length - 1
        ? left
        : Math.floor((discount * amount) / total);
    left -= share;
    return amount - share;
  });
}

export function quote(
  db: Db,
  user: User | null,
  lines: QuoteLine[],
  couponCode = "",
  now = new Date(),
): Quote {
  const amounts = lines.map((line) => line.quantity * line.unit_price_cents);
  const subtotal = amounts.reduce((sum, amount) => sum + amount, 0);
  const plan = planFor(db, user);
  const memberDiscount = plan
    ? Math.round((subtotal * plan.discount_percent) / 100)
    : 0;
  const coupon = couponCode.trim()
    ? new CouponValidator(db).validate(couponCode, user, subtotal, now)
    : null;
  const couponCut = coupon
    ? couponDiscount(coupon, subtotal - memberDiscount)
    : 0;
  const shipping = subtotal === 0 || plan?.free_shipping ? 0 : SHIPPING_CENTS;
  return {
    subtotal_cents: subtotal,
    member_discount_cents: memberDiscount,
    coupon_discount_cents: couponCut,
    shipping_cents: shipping,
    total_cents: subtotal - memberDiscount - couponCut + shipping,
    coupon_code: coupon?.code ?? null,
    line_paid_cents: allocate(amounts, memberDiscount + couponCut),
  };
}
