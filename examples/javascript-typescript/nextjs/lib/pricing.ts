import { CouponError } from "./errors.ts";
import { formatPrice, percentOf } from "./money.ts";

export const SHIPPING_CENTS = 599;
export const FREE_SHIPPING_FROM_CENTS = 7500;

export interface CouponRow {
  id: number;
  code: string;
  kind: "percent" | "fixed";
  value: number;
  starts_at: string | null;
  ends_at: string | null;
  min_subtotal_cents: number;
  members_only: number;
  usage_limit: number | null;
  active: number;
}
export interface CouponUsage {
  isMember: boolean;
  usedByCustomer: boolean;
  totalUses: number;
  now: Date;
}
export interface Plan {
  id: number;
  slug: string;
  name: string;
  price_cents: number;
  discount_percent: number;
  free_shipping: number;
}
export interface Quote {
  subtotal: number;
  memberDiscount: number;
  couponDiscount: number;
  shipping: number;
  total: number;
}

export class CouponRule {
  readonly coupon: CouponRow;
  constructor(coupon: CouponRow) {
    this.coupon = coupon;
  }

  rejection(subtotalCents: number, usage: CouponUsage): string | null {
    const { code } = this.coupon;
    const now = usage.now.toISOString();
    if (!this.coupon.active) return `Coupon ${code} is no longer active.`;
    if (this.coupon.starts_at && now < this.coupon.starts_at)
      return `Coupon ${code} is not valid yet.`;
    if (this.coupon.ends_at && now > this.coupon.ends_at)
      return `Coupon ${code} has expired.`;
    if (subtotalCents < this.coupon.min_subtotal_cents) {
      return (
        `Coupon ${code} needs a subtotal of at least ` +
        `${formatPrice(this.coupon.min_subtotal_cents)}.`
      );
    }
    if (this.coupon.members_only && !usage.isMember)
      return `Coupon ${code} is for members only.`;
    if (
      this.coupon.usage_limit !== null &&
      usage.totalUses >= this.coupon.usage_limit
    )
      return `Coupon ${code} has reached its usage limit.`;
    if (usage.usedByCustomer) return `You have already used coupon ${code}.`;
    return null;
  }

  assertValid(subtotalCents: number, usage: CouponUsage): void {
    const reason = this.rejection(subtotalCents, usage);
    if (reason) throw new CouponError(reason);
  }

  discount(subtotalCents: number): number {
    const raw =
      this.coupon.kind === "percent"
        ? percentOf(subtotalCents, this.coupon.value)
        : this.coupon.value;
    return Math.min(subtotalCents, raw);
  }
}

export function quote(
  subtotal: number,
  plan: Plan | null = null,
  coupon: CouponRule | null = null,
): Quote {
  const memberDiscount = plan ? percentOf(subtotal, plan.discount_percent) : 0;
  const couponDiscount = coupon
    ? coupon.discount(subtotal - memberDiscount)
    : 0;
  const freeShipping =
    subtotal === 0 ||
    Boolean(plan?.free_shipping) ||
    subtotal >= FREE_SHIPPING_FROM_CENTS;
  const shipping = freeShipping ? 0 : SHIPPING_CENTS;
  return {
    subtotal,
    memberDiscount,
    couponDiscount,
    shipping,
    total: subtotal - memberDiscount - couponDiscount + shipping,
  };
}

// Spreads what was paid for goods over lines in proportion to list price; the
// last line absorbs rounding.
export function allocatePaid(
  lineTotals: number[],
  paidGoods: number,
): number[] {
  const subtotal = lineTotals.reduce((sum, value) => sum + value, 0);
  let left = paidGoods;
  return lineTotals.map((lineTotal, index) => {
    if (index === lineTotals.length - 1) return left;
    const share = subtotal ? Math.round((paidGoods * lineTotal) / subtotal) : 0;
    left -= share;
    return share;
  });
}

export interface ReturnPart {
  paid: number;
  quantity: number;
  returnQuantity: number;
}

export function returnRefund(
  parts: ReturnPart[],
  feePercent: number,
  refundable: number,
): number {
  const gross = parts.reduce(
    (sum, part) =>
      sum + Math.floor((part.paid * part.returnQuantity) / part.quantity),
    0,
  );
  return Math.max(
    0,
    Math.min(gross - percentOf(gross, feePercent), refundable),
  );
}
