import { formatPrice } from "../format.js";
import { insert, transaction } from "./db.js";
import {
  AuthorizationError,
  CouponError,
  NotFoundError,
  ValidationError,
} from "./errors.js";

/** @typedef {{ code: string, kind: 'percent' | 'fixed', amount: number,
 * startsAt: string, endsAt: string, minSubtotal: number, membersOnly: 0 | 1,
 * usageLimit: number | null }} CouponInput
 */

const CODE_PATTERN = /^[A-Z0-9][A-Z0-9_-]{2,31}$/;
const MONEY_PATTERN = /^\d{1,7}(\.\d{1,2})?$/;

/** Returns the coupon or throws a CouponError naming the exact rule that failed. */
export function findValidCoupon(
  db,
  code,
  { userId = null, subtotal = 0, member = false } = {},
  at = new Date(),
) {
  const coupon = db
    .prepare("SELECT * FROM coupons WHERE code = ?")
    .get(String(code).trim());
  if (!coupon) throw new CouponError("This coupon code does not exist.");
  const now = at.toISOString();
  if (now < coupon.starts_at)
    throw new CouponError("This coupon is not active yet.");
  if (now > coupon.ends_at) throw new CouponError("This coupon has expired.");
  if (subtotal < coupon.min_subtotal_cents)
    throw new CouponError(
      `This coupon needs a subtotal of at least ${formatPrice(coupon.min_subtotal_cents)}.`,
    );
  if (coupon.members_only && !member)
    throw new CouponError("This coupon is for members only.");
  const used = db
    .prepare("SELECT count(*) AS n FROM coupon_redemptions WHERE coupon_id = ?")
    .get(coupon.id).n;
  if (coupon.usage_limit !== null && used >= coupon.usage_limit)
    throw new CouponError("This coupon has reached its usage limit.");
  if (
    userId &&
    db
      .prepare(
        "SELECT 1 FROM coupon_redemptions WHERE coupon_id = ? AND user_id = ?",
      )
      .get(coupon.id, userId)
  ) {
    throw new CouponError("You have already used this coupon.");
  }
  return { ...coupon };
}

export function listCoupons(db) {
  return db
    .prepare(
      `SELECT c.*, (SELECT count(*) FROM coupon_redemptions r WHERE r.coupon_id = c.id) AS used
    FROM coupons c ORDER BY c.code`,
    )
    .all()
    .map((row) => ({ ...row }));
}

export function getCoupon(db, couponId) {
  const row = db.prepare("SELECT * FROM coupons WHERE id = ?").get(couponId);
  if (!row) throw new NotFoundError("Coupon not found.");
  return { ...row };
}

/** Stored coupon → admin form values (euros and calendar dates, as typed). */
export function couponFormValues(coupon) {
  return {
    code: coupon.code,
    kind: coupon.kind,
    amount:
      coupon.kind === "fixed"
        ? (coupon.amount / 100).toFixed(2)
        : String(coupon.amount),
    startsAt: coupon.starts_at.slice(0, 10),
    endsAt: coupon.ends_at.slice(0, 10),
    minSubtotal: (coupon.min_subtotal_cents / 100).toFixed(2),
    membersOnly: coupon.members_only ? "on" : "",
    usageLimit: coupon.usage_limit === null ? "" : String(coupon.usage_limit),
  };
}

const toCents = (text) =>
  MONEY_PATTERN.test(String(text).trim())
    ? Math.round(Number(text) * 100)
    : NaN;
const isDate = (text) =>
  /^\d{4}-\d{2}-\d{2}$/.test(text) &&
  new Date(`${text}T00:00:00Z`).toISOString().startsWith(text);

/** Validates the admin form; money arrives in euros and is stored in cents.
 * @returns {CouponInput}
 */
export function parseCouponForm(input) {
  /** @type {Record<string, string>} */
  const fields = {};
  const code = String(input.code ?? "")
    .trim()
    .toUpperCase();
  if (!CODE_PATTERN.test(code))
    fields.code = "Use 3 to 32 letters, digits, - or _.";
  const kind = input.kind;
  let amount = NaN;
  if (kind === "percent") {
    amount = Number(String(input.amount ?? "").trim());
    if (!Number.isInteger(amount) || amount < 1 || amount > 100)
      fields.amount = "A percentage must be a whole number from 1 to 100.";
  } else if (kind === "fixed") {
    amount = toCents(input.amount ?? "");
    if (!(amount > 0))
      fields.amount = "Enter an amount above €0.00, like 5 or 7.50.";
  } else {
    fields.kind = "Choose percent or fixed.";
  }
  const startsAt = String(input.startsAt ?? "");
  const endsAt = String(input.endsAt ?? "");
  if (!isDate(startsAt)) fields.startsAt = "Enter a valid start date.";
  if (!isDate(endsAt)) fields.endsAt = "Enter a valid end date.";
  else if (!fields.startsAt && endsAt < startsAt)
    fields.endsAt = "The end date must be on or after the start date.";
  const minSubtotal = toCents(String(input.minSubtotal ?? "").trim() || "0");
  if (Number.isNaN(minSubtotal)) fields.minSubtotal = "Enter €0.00 or more.";
  const limitText = String(input.usageLimit ?? "").trim();
  const usageLimit = limitText === "" ? null : Number(limitText);
  if (usageLimit !== null && (!Number.isInteger(usageLimit) || usageLimit < 1))
    fields.usageLimit =
      "Leave empty for unlimited, or use a whole number from 1.";
  if (Object.keys(fields).length)
    throw new ValidationError("Check the highlighted fields.", fields);
  const membersOnly =
    input.membersOnly === "on" || input.membersOnly === true ? 1 : 0;
  return {
    code,
    kind,
    amount,
    startsAt: `${startsAt}T00:00:00.000Z`,
    endsAt: `${endsAt}T23:59:59.999Z`,
    minSubtotal,
    membersOnly,
    usageLimit,
  };
}

/**
 * Creates (couponId null) or edits a coupon. Orders keep their own discount amounts,
 * so edits only affect future checkouts. @returns {number} the coupon id
 */
export function saveCoupon(db, input, actor, couponId = null) {
  if (actor?.role !== "manager")
    throw new AuthorizationError("Only managers manage coupons.");
  const coupon = parseCouponForm(input);
  return transaction(db, () => {
    if (couponId !== null) getCoupon(db, couponId);
    if (
      db
        .prepare("SELECT 1 FROM coupons WHERE code = ? AND id IS NOT ?")
        .get(coupon.code, couponId)
    ) {
      throw new ValidationError("Check the highlighted fields.", {
        code: "Another coupon already uses this code.",
      });
    }
    const values = [
      coupon.code,
      coupon.kind,
      coupon.amount,
      coupon.startsAt,
      coupon.endsAt,
      coupon.minSubtotal,
      coupon.membersOnly,
      coupon.usageLimit,
    ];
    if (couponId === null) {
      return insert(
        db,
        `INSERT
            INTO coupons (code, kind, amount, starts_at, ends_at,
            min_subtotal_cents, members_only, usage_limit)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
        ...values,
      );
    }
    const used = db
      .prepare(
        "SELECT count(*) AS n FROM coupon_redemptions WHERE coupon_id = ?",
      )
      .get(couponId).n;
    if (coupon.usageLimit !== null && coupon.usageLimit < used) {
      throw new ValidationError("Check the highlighted fields.", {
        usageLimit: `Already used ${used} times; the limit cannot be lower.`,
      });
    }
    db.prepare(
      `UPDATE coupons
        SET code = ?,
          kind = ?, amount = ?, starts_at = ?, ends_at = ?,
          min_subtotal_cents = ?, members_only = ?,
      usage_limit = ? WHERE id = ?`,
    ).run(...values, couponId);
    return couponId;
  });
}
