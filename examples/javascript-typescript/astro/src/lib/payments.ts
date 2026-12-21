import { PaymentDeclinedError, ValidationError } from "./errors.ts";

export interface Charge {
  ref: string;
  amountCents: number;
  reference: string;
}
export interface PaymentGateway {
  charge(amountCents: number, cardNumber: string, reference: string): Charge;
  refund(ref: string, amountCents: number): void;
}

// Simulated card processor: cards ending in 0002 are declined, nothing leaves the process.
export class SimulatedGateway implements PaymentGateway {
  readonly charges: Charge[] = [];
  readonly refunds: { ref: string; amountCents: number }[] = [];

  charge(amountCents: number, cardNumber: string, reference: string): Charge {
    const digits = cardNumber.replace(/[\s-]/g, "");
    if (!/^\d{12,19}$/.test(digits))
      throw new ValidationError("Enter a card number of 12 to 19 digits.");
    if (digits.endsWith("0002"))
      throw new PaymentDeclinedError(
        "The card was declined. Nothing was charged.",
      );
    const charge = {
      ref: `PAY-${String(this.charges.length + 1).padStart(5, "0")}-${reference}`,
      amountCents,
      reference,
    };
    this.charges.push(charge);
    return charge;
  }

  refund(ref: string, amountCents: number): void {
    if (amountCents > 0) this.refunds.push({ ref, amountCents });
  }
}

export const gateway: PaymentGateway = new SimulatedGateway();
