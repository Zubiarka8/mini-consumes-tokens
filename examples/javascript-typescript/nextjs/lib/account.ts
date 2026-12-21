import { all, one, run, transaction, type Db } from "./db.ts";
import { ValidationError } from "./errors.ts";
import { charge } from "./payments.ts";
import type { Plan } from "./pricing.ts";

export interface Address {
  id: number;
  label: string;
  line1: string;
  city: string;
  postal_code: string;
  is_default: number;
}
export interface AddressInput {
  label: string;
  line1: string;
  city: string;
  postal_code: string;
}

export const MEMBERSHIP_DAYS = 365;

export function listAddresses(db: Db, userId: number): Address[] {
  return all<Address>(
    db,
    `SELECT id, label, line1, city, postal_code, is_default
      FROM addresses
      WHERE user_id = ?
      ORDER BY is_default DESC, id`,
    userId,
  );
}

export function formatAddress(address: AddressInput): string {
  return `${address.label}: ${address.line1}, ${address.postal_code} ${address.city}`;
}

export function addAddress(
  db: Db,
  userId: number,
  input: AddressInput,
  makeDefault: boolean = false,
): number {
  const clean = {
    label: input.label.trim(),
    line1: input.line1.trim(),
    city: input.city.trim(),
    postal_code: input.postal_code.trim(),
  };
  if (!clean.label || !clean.line1 || !clean.city || !clean.postal_code)
    throw new ValidationError("Fill in every address field.");
  return transaction(db, () => {
    const first = listAddresses(db, userId).length === 0;
    if (makeDefault)
      run(db, "UPDATE addresses SET is_default = 0 WHERE user_id = ?", userId);
    return run(
      db,
      `INSERT INTO addresses (user_id, label, line1, city, postal_code, is_default)
        VALUES (?, ?, ?, ?, ?, ?)`,
      userId,
      clean.label,
      clean.line1,
      clean.city,
      clean.postal_code,
      first || makeDefault ? 1 : 0,
    ).id;
  });
}

export function setDefaultAddress(
  db: Db,
  userId: number,
  addressId: number,
): void {
  transaction(db, () => {
    if (
      !one(
        db,
        "SELECT id FROM addresses WHERE id = ? AND user_id = ?",
        addressId,
        userId,
      )
    )
      throw new ValidationError("Address not found.");
    run(db, "UPDATE addresses SET is_default = 0 WHERE user_id = ?", userId);
    run(db, "UPDATE addresses SET is_default = 1 WHERE id = ?", addressId);
  });
}

export function listPlans(db: Db): Plan[] {
  return all<Plan>(db, "SELECT * FROM plans ORDER BY price_cents");
}

export function joinMembership(
  db: Db,
  userId: number,
  planSlug: string,
  cardNumber: string,
  now: Date = new Date(),
): Plan {
  return transaction(db, () => {
    const plan = one<Plan>(db, "SELECT * FROM plans WHERE slug = ?", planSlug);
    if (!plan) throw new ValidationError("Choose a membership plan.");
    const until = new Date(
      now.getTime() + MEMBERSHIP_DAYS * 86_400_000,
    ).toISOString();
    run(
      db,
      "UPDATE users SET plan_id = ?, member_until = ? WHERE id = ?",
      plan.id,
      until,
      userId,
    );
    charge(db, userId, plan.price_cents, cardNumber, `${plan.name} membership`);
    return plan;
  });
}
