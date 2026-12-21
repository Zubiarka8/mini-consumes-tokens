import { formatAddress } from "./accounts.js";
import { clearCart, getCartLines } from "./cart.js";
import { findValidCoupon } from "./coupons.js";
import { insert, transaction } from "./db.js";
import { ValidationError } from "./errors.js";
import { moveStock } from "./inventory.js";
import { Outbox } from "./mail.js";
import { getMembership } from "./membership.js";
import { defaultGateway, recordPayment } from "./payments.js";
import { quote } from "./pricing.js";
import { activePolicy } from "./returns.js";

/**
 * Places an order in one transaction: reserve stock in product id order, then charge last,
 * so a decline rolls everything back. The idempotency key makes a retried form
 * return the first order.
 * @returns {{ orderId: number, replayed: boolean }}
 */
export function placeOrder(
  db,
  {
    user,
    cartId,
    couponCode = "",
    card = "",
    idempotencyKey = "",
    addressId = 0,
  },
  gateway = defaultGateway,
  at = new Date(),
) {
  if (!idempotencyKey)
    throw new ValidationError(
      "This checkout form expired. Reload the cart and try again.",
    );
  const previous = db
    .prepare("SELECT id FROM orders WHERE user_id = ? AND idempotency_key = ?")
    .get(user.id, idempotencyKey);
  if (previous) return { orderId: previous.id, replayed: true };
  const address = db
    .prepare("SELECT * FROM addresses WHERE id = ? AND user_id = ?")
    .get(addressId, user.id);
  if (!address)
    throw new ValidationError("Choose a delivery address.", {
      address: "Choose a delivery address.",
    });
  const plan = getMembership(db, user.id);

  const orderId = transaction(db, () => {
    const lines = getCartLines(db, cartId);
    if (!lines.length) throw new ValidationError("Your cart is empty.");
    const locked = lines.find((line) => line.members_only && !plan);
    if (locked)
      throw new ValidationError(`${locked.name} is for members only.`);
    const subtotal = lines.reduce((sum, line) => sum + line.line_cents, 0);
    const coupon = String(couponCode).trim()
      ? findValidCoupon(
          db,
          couponCode,
          { userId: user.id, subtotal, member: Boolean(plan) },
          at,
        )
      : null;
    const totals = quote(lines, { plan, coupon });
    const id = insert(
      db,
      `INSERT
          INTO orders (user_id, idempotency_key, policy_id, coupon_id, address,
          subtotal_cents, discount_cents,
        shipping_cents, total_cents, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      user.id,
      idempotencyKey,
      activePolicy(db).id,
      coupon?.id ?? null,
      formatAddress(address),
      totals.subtotal,
      totals.discount,
      totals.shipping,
      totals.total,
      at.toISOString(),
    );
    lines.forEach((line, index) => {
      db.prepare(
        `INSERT
            INTO order_lines (order_id, product_id, name, unit_price_cents,
            quantity, paid_cents)
          VALUES (?, ?, ?, ?, ?, ?)`,
      ).run(
        id,
        line.product_id,
        line.name,
        line.price_cents,
        line.quantity,
        totals.paid[index],
      );
      moveStock(db, line.product_id, -line.quantity, "sale", id, at);
    });
    if (coupon)
      db.prepare(
        "INSERT INTO coupon_redemptions (coupon_id, user_id, order_id) VALUES (?, ?, ?)",
      ).run(coupon.id, user.id, id);
    db.prepare(
      `INSERT INTO shipment_events (order_id, from_status, to_status, created_at)
        VALUES (?, NULL, 'pending', ?)`,
    ).run(id, at.toISOString());
    clearCart(db, cartId);
    const { reference } = gateway.charge(totals.total, card);
    recordPayment(db, user.id, "charge", totals.total, reference, id, at);
    return id;
  });

  new Outbox(db).send(
    user.email,
    `Order #${orderId} confirmed`,
    `Thank you, ${user.name}. We will email you when it ships.`,
    at,
  );
  return { orderId, replayed: false };
}
