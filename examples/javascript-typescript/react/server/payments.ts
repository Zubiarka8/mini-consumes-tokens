import { randomBytes } from "node:crypto";
import { HttpError } from "./db.ts";

export const TEST_CARD = "4242 4242 4242 4242";
export const DECLINED_CARD = "4000 0000 0000 0002";

/** In-process stand-in for a card processor: approves the test card, declines everything else. */
export class SimulatedGateway {
  charges = 0;

  charge(cardNumber: string, amountCents: number, description: string): string {
    const digits = String(cardNumber ?? "").replace(/\s/g, "");
    if (!/^\d{16}$/.test(digits))
      throw new HttpError(400, "Enter a 16-digit card number.");
    if (digits !== TEST_CARD.replace(/\s/g, ""))
      throw new HttpError(402, "The card was declined. Nothing was charged.");
    if (amountCents < 0)
      throw new HttpError(400, `Invalid amount for ${description}.`);
    this.charges += 1;
    return `ch_${randomBytes(6).toString("hex")}`;
  }

  refund(chargeReference: string, amountCents: number): string {
    if (amountCents <= 0) throw new HttpError(400, "Nothing to refund.");
    return `re_${chargeReference.slice(3)}_${randomBytes(3).toString("hex")}`;
  }
}

export const gateway = new SimulatedGateway();
