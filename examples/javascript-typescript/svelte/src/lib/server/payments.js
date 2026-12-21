import { insert } from "./db.js";
import { PaymentDeclinedError, ValidationError } from "./errors.js";

/** Test card that the simulated gateway always declines. */
export const DECLINED_CARD = "4000000000000002";

export class PaymentGateway {
  /** @returns {{ reference: string }} */
  charge(amountCents, card) {
    throw new Error(
      `${this.constructor.name} cannot charge ${amountCents} to ${card}`,
    );
  }
}

/** In-process stand-in for a card processor: no network, deterministic references. */
export class SimulatedGateway extends PaymentGateway {
  charge(amountCents, card = "") {
    const digits = String(card).replace(/\D/g, "");
    if (digits.length < 12 || digits.length > 19)
      throw new ValidationError("Enter a card number.", {
        card: "Enter 12 to 19 digits.",
      });
    if (digits === DECLINED_CARD) throw new PaymentDeclinedError();
    return { reference: `SIM-${digits.slice(-4)}-${amountCents}` };
  }
}

export const defaultGateway = new SimulatedGateway();

/** @param {'charge' | 'refund' | 'membership'} kind */
export function recordPayment(
  db,
  userId,
  kind,
  amountCents,
  reference,
  orderId = null,
  at = new Date(),
) {
  return insert(
    db,
    `INSERT INTO payments (user_id, order_id, kind, amount_cents, reference, created_at)
      VALUES (?, ?, ?, ?, ?, ?)`,
    userId,
    orderId,
    kind,
    amountCents,
    reference,
    at.toISOString(),
  );
}
