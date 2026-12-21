import { PaymentDeclined, ValidationError } from "./errors.ts";
import { run, type Db } from "./db.ts";

export const DECLINED_SUFFIX = "0002";

export function normalizeCard(cardNumber: string): string {
  const digits = cardNumber.replace(/[\s-]/g, "");
  if (!/^\d{12,19}$/.test(digits))
    throw new ValidationError("Enter a card number of 12 to 19 digits.");
  return digits;
}

// Simulated processor: cards ending in 0002 are declined, everything else is approved.
export function charge(
  db: Db,
  userId: number,
  amountCents: number,
  cardNumber: string,
  memo: string,
  orderId: number | null = null,
): void {
  const digits = normalizeCard(cardNumber);
  if (digits.endsWith(DECLINED_SUFFIX))
    throw new PaymentDeclined("The card was declined. Nothing was charged.");
  run(
    db,
    `INSERT INTO payments (user_id, order_id, kind, amount_cents, memo, created_at)
      VALUES (?, ?, 'charge', ?, ?, ?)`,
    userId,
    orderId,
    amountCents,
    memo,
    new Date().toISOString(),
  );
}

export function refund(
  db: Db,
  userId: number,
  orderId: number,
  amountCents: number,
  memo: string,
): void {
  if (amountCents <= 0) return;
  run(
    db,
    `INSERT INTO payments (user_id, order_id, kind, amount_cents, memo, created_at)
      VALUES (?, ?, 'refund', ?, ?, ?)`,
    userId,
    orderId,
    amountCents,
    memo,
    new Date().toISOString(),
  );
}
