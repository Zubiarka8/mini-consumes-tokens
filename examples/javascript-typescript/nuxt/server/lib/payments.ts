import { cardError } from "../../shared/validation.ts";
import { PaymentDeclined, StoreError } from "./errors.ts";

// shortcut: simulated in-process processor; cards ending in 0002 decline. Swap
// in a gateway client for real payments.
export function chargeCard(
  card: string,
  amountCents: number,
  reference: string,
): string {
  const invalid = cardError(card);
  if (invalid) throw new StoreError(invalid, 400, "card");
  const digits = card.replace(/[\s-]/g, "");
  if (!Number.isInteger(amountCents) || amountCents < 0)
    throw new StoreError("Invalid payment amount");
  if (digits.endsWith("0002")) throw new PaymentDeclined();
  return reference;
}
