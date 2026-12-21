export const SHIPPING_CENTS = 495;
export const FREE_SHIPPING_FROM_CENTS = 5000;

/**
 * @typedef {{ line_cents: number }} PricedLine
 * @typedef {{ subtotal: number, memberDiscount: number, couponDiscount: number,
 * discount: number, shipping: number, total: number, paid: number[] }} Quote
 */

/** @param {PricedLine[]} lines @returns {Quote} */
export function quote(lines, { plan = null, coupon = null } = {}) {
  const subtotal = lines.reduce((sum, line) => sum + line.line_cents, 0);
  const memberDiscount = plan
    ? Math.round((subtotal * plan.discount_percent) / 100)
    : 0;
  const afterMember = subtotal - memberDiscount;
  let couponDiscount = 0;
  if (coupon)
    couponDiscount =
      coupon.kind === "percent"
        ? Math.round((afterMember * coupon.amount) / 100)
        : Math.min(coupon.amount, afterMember);
  const discount = memberDiscount + couponDiscount;
  const shipping =
    subtotal === 0 ||
    plan?.free_shipping ||
    subtotal >= FREE_SHIPPING_FROM_CENTS
      ? 0
      : SHIPPING_CENTS;
  return {
    subtotal,
    memberDiscount,
    couponDiscount,
    discount,
    shipping,
    total: subtotal - discount + shipping,
    paid: allocateDiscount(
      lines.map((line) => line.line_cents),
      discount,
    ),
  };
}

/** Spreads a discount over lines pro rata (largest remainder), returning what
 * each line actually paid.
 */
export function allocateDiscount(amounts, discount) {
  const subtotal = amounts.reduce((sum, amount) => sum + amount, 0);
  if (!subtotal || !discount) return [...amounts];
  const exact = amounts.map((amount) => (discount * amount) / subtotal);
  const shares = exact.map(Math.floor);
  let left = discount - shares.reduce((sum, share) => sum + share, 0);
  const order = exact
    .map((value, index) => [value - shares[index], index])
    .sort((a, b) => b[0] - a[0] || a[1] - b[1]);
  for (const [, index] of order) {
    if (left-- <= 0) break;
    shares[index] += 1;
  }
  return amounts.map((amount, index) => amount - shares[index]);
}
