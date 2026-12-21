import { all, one, run, transaction, type Db } from "./db.ts";
import { ValidationError } from "./errors.ts";
import { moveStock } from "./inventory.ts";
import type { CouponRow } from "./pricing.ts";
import type { Policy } from "./orders.ts";

export interface InventoryRow {
  id: number;
  slug: string;
  name: string;
  stock: number;
  price_cents: number;
  members_only: number;
}
export interface CouponInput {
  code: string;
  kind: string;
  value: number;
  minSubtotalCents: number;
  membersOnly: boolean;
  usageLimit: number | null;
  endsAt: string | null;
}

export function listInventory(db: Db, q: string = ""): InventoryRow[] {
  return all<InventoryRow>(
    db,
    `SELECT id, slug, name, stock, price_cents, members_only
      FROM products
      WHERE name LIKE ?
      ORDER BY stock, name`,
    `%${q.trim()}%`,
  );
}

export function restock(db: Db, productId: number, quantity: number): void {
  if (!Number.isInteger(quantity) || quantity < 1 || quantity > 1000)
    throw new ValidationError("Restock between 1 and 1000 units.");
  transaction(db, () => moveStock(db, productId, quantity, "restock", "admin"));
}

export function listCoupons(db: Db): (CouponRow & { uses: number })[] {
  return all(
    db,
    `SELECT c.*, (SELECT COUNT(*)
      FROM coupon_redemptions r
      WHERE r.coupon_id = c.id) AS uses
      FROM coupons c
      ORDER BY c.code`,
  );
}

export function createCoupon(db: Db, input: CouponInput): number {
  const code = input.code.trim().toUpperCase();
  if (!/^[A-Z0-9]{3,20}$/.test(code))
    throw new ValidationError("Codes use 3 to 20 letters or digits.");
  if (input.kind !== "percent" && input.kind !== "fixed")
    throw new ValidationError("Choose percent or fixed.");
  if (
    !Number.isInteger(input.value) ||
    input.value < 1 ||
    (input.kind === "percent" && input.value > 100)
  ) {
    throw new ValidationError(
      "Percent coupons take 1 to 100; fixed coupons take a positive amount in cents.",
    );
  }
  if (
    input.usageLimit !== null &&
    (!Number.isInteger(input.usageLimit) || input.usageLimit < 1)
  )
    throw new ValidationError("Usage limit must be at least 1.");
  if (one(db, "SELECT id FROM coupons WHERE code = ?", code))
    throw new ValidationError(`Coupon ${code} already exists.`);
  return run(
    db,
    `INSERT
        INTO coupons (code, kind, value, ends_at, min_subtotal_cents,
        members_only, usage_limit)
      VALUES (?, ?, ?, ?, ?, ?, ?)`,
    code,
    input.kind,
    input.value,
    input.endsAt,
    Math.max(0, input.minSubtotalCents || 0),
    input.membersOnly ? 1 : 0,
    input.usageLimit,
  ).id;
}

export function setCouponActive(
  db: Db,
  couponId: number,
  active: boolean,
): void {
  run(
    db,
    "UPDATE coupons SET active = ? WHERE id = ?",
    active ? 1 : 0,
    couponId,
  );
}

export function listPolicies(db: Db): Policy[] {
  return all<Policy>(db, "SELECT * FROM return_policies ORDER BY version DESC");
}

// Policies are versioned, never edited: existing orders keep the version they were placed under.
export function createPolicy(
  db: Db,
  windowDays: number,
  feePercent: number,
): number {
  if (!Number.isInteger(windowDays) || windowDays < 1 || windowDays > 365)
    throw new ValidationError("Return window must be 1 to 365 days.");
  if (!Number.isInteger(feePercent) || feePercent < 0 || feePercent > 100)
    throw new ValidationError("Restocking fee must be 0 to 100 percent.");
  return transaction(db, () => {
    const version =
      (one<{ v: number | null }>(
        db,
        "SELECT MAX(version) AS v FROM return_policies",
      )!.v ?? 0) + 1;
    run(db, "UPDATE return_policies SET active = 0");
    return run(
      db,
      `INSERT INTO return_policies (version, window_days, restocking_fee_percent, active)
        VALUES (?, ?, ?, 1)`,
      version,
      windowDays,
      feePercent,
    ).id;
  });
}

export function activatePolicy(db: Db, policyId: number): void {
  transaction(db, () => {
    if (!one(db, "SELECT id FROM return_policies WHERE id = ?", policyId))
      throw new ValidationError("Policy not found.");
    run(db, "UPDATE return_policies SET active = 0");
    run(db, "UPDATE return_policies SET active = 1 WHERE id = ?", policyId);
  });
}
