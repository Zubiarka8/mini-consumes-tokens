import type { Db } from "./db.ts";
import { transaction } from "./db.ts";
import { validateCoupon, validatePolicy } from "../../shared/validation.ts";
import { NotFoundError, rejectInvalid, StoreError } from "./errors.ts";
import type { Coupon } from "./pricing.ts";

export interface ReturnPolicy {
  id: number;
  version: number;
  window_days: number;
  restocking_fee_percent: number;
  summary: string;
  active: number;
}

export function listCoupons(db: Db): (Coupon & { used: number })[] {
  return db
    .prepare(
      `SELECT c.*, (SELECT COUNT(*) FROM coupon_redemptions r WHERE r.coupon_code = c.code) AS used
    FROM coupons c ORDER BY c.code`,
    )
    .all() as never;
}

export function saveCoupon(db: Db, input: Record<string, unknown>): Coupon {
  rejectInvalid(validateCoupon(input));
  const code = String(input.code).trim().toUpperCase();
  const kind = String(input.kind);
  const value = Number(input.value);
  const minimum = Number(input.min_subtotal_cents || 0);
  const limit =
    input.usage_limit === "" ||
    input.usage_limit === null ||
    input.usage_limit === undefined
      ? null
      : Number(input.usage_limit);
  const from = new Date(String(input.valid_from));
  const until = new Date(String(input.valid_until));
  db.prepare(
    `INSERT
        INTO coupons (code, kind, value, min_subtotal_cents, members_only,
        valid_from, valid_until, usage_limit, active)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1)
      ON CONFLICT (code) DO UPDATE
      SET kind = excluded.kind, value = excluded.value,
    min_subtotal_cents = excluded.min_subtotal_cents,
      members_only = excluded.members_only, valid_from = excluded.valid_from,
    valid_until = excluded.valid_until, usage_limit = excluded.usage_limit`,
  ).run(
    code,
    kind,
    value,
    minimum,
    input.members_only ? 1 : 0,
    from.toISOString(),
    until.toISOString(),
    limit,
  );
  return db
    .prepare("SELECT * FROM coupons WHERE code = ?")
    .get(code) as unknown as Coupon;
}

export function setCouponActive(db: Db, code: string, active: boolean): void {
  if (
    !db
      .prepare("UPDATE coupons SET active = ? WHERE code = ?")
      .run(active ? 1 : 0, code).changes
  )
    throw new NotFoundError("Coupon");
}

export function listPolicies(db: Db): ReturnPolicy[] {
  return db
    .prepare("SELECT * FROM return_policies ORDER BY version")
    .all() as unknown as ReturnPolicy[];
}

export function activePolicy(db: Db): ReturnPolicy {
  const policy = db
    .prepare("SELECT * FROM return_policies WHERE active = 1")
    .get() as ReturnPolicy | undefined;
  if (!policy)
    throw new StoreError(
      "No active return policy; a manager must activate one",
      409,
    );
  return policy;
}

// Policies are versioned, never edited: orders keep the version they were placed under.
export function createPolicy(
  db: Db,
  input: Record<string, unknown>,
  activate = false,
): ReturnPolicy {
  rejectInvalid(validatePolicy(input));
  const windowDays = Number(input.window_days);
  const fee = Number(input.restocking_fee_percent);
  const summary = String(input.summary).trim();
  return transaction(db, () => {
    const version = (
      db
        .prepare(
          "SELECT COALESCE(MAX(version), 0) + 1 AS v FROM return_policies",
        )
        .get() as { v: number }
    ).v;
    const id = Number(
      db
        .prepare(
          `INSERT
              INTO return_policies (version, window_days,
              restocking_fee_percent, summary)
            VALUES (?, ?, ?, ?)`,
        )
        .run(version, windowDays, fee, summary).lastInsertRowid,
    );
    if (activate) activatePolicy(db, id);
    return db
      .prepare("SELECT * FROM return_policies WHERE id = ?")
      .get(id) as unknown as ReturnPolicy;
  });
}

export function activatePolicy(db: Db, id: number): void {
  transaction(db, () => {
    if (!db.prepare("SELECT 1 FROM return_policies WHERE id = ?").get(id))
      throw new NotFoundError("Return policy");
    db.prepare("UPDATE return_policies SET active = 0 WHERE active = 1").run();
    db.prepare("UPDATE return_policies SET active = 1 WHERE id = ?").run(id);
  });
}
