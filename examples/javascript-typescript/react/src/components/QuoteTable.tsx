import { formatMoney } from "../api/client";
import type { Quote } from "../types";

export function QuoteTable({ quote }: { quote: Quote }) {
  return (
    <dl className="quote">
      <dt>Subtotal</dt>
      <dd>{formatMoney(quote.subtotalCents)}</dd>
      {quote.memberDiscountCents > 0 && (
        <>
          <dt>Member discount</dt>
          <dd>−{formatMoney(quote.memberDiscountCents)}</dd>
        </>
      )}
      {quote.couponCode && (
        <>
          <dt>Coupon {quote.couponCode}</dt>
          <dd>−{formatMoney(quote.couponDiscountCents)}</dd>
        </>
      )}
      <dt>Shipping</dt>
      <dd>{quote.shippingCents ? formatMoney(quote.shippingCents) : "Free"}</dd>
      <dt>Total</dt>
      <dd>
        <strong>{formatMoney(quote.totalCents)}</strong>
      </dd>
    </dl>
  );
}
