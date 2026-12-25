import { randomUUID } from "node:crypto";
import { nowIso } from "./db.js";
import { cardNumberError } from "../shared/validation.js";
import { PaymentDeclined, ValidationError } from "./errors.js";

// Simulated gateway: this test card always declines, any other 16-digit number succeeds.
export const DECLINED_CARD = "4000000000000002";

export function charge(db, cardNumber, amountCents, description) {
  const invalid = cardNumberError(cardNumber);
  if (invalid)
    throw new ValidationError("Please fix the highlighted fields.", {
      card_number: invalid,
    });
  const digits = cardNumber.replace(/\s+/g, "");
  if (digits === DECLINED_CARD) throw new PaymentDeclined();
  return record(db, "charge", amountCents, description);
}

export function refund(db, amountCents, description) {
  return amountCents > 0
    ? record(db, "refund", amountCents, description)
    : null;
}

function record(db, kind, amountCents, description) {
  const reference = `${kind === "charge" ? "CH" : "RF"}-${randomUUID().slice(0, 8).toUpperCase()}`;
  db.prepare(
    `
      INSERT INTO payments (kind, amount_cents, reference, description, created_at)
      VALUES (?,
    ` + "?, ?, ?, ?)",
  ).run(kind, amountCents, reference, description, nowIso());
  return reference;
}
