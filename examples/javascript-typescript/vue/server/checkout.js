import { formatMoney } from "../shared/money.js";
import { ownedAddress, requireUser } from "./accounts.js";
import { cartLines, findCart } from "./cart.js";
import { nowIso, transaction } from "./db.js";
import { Conflict, PermissionDenied, ValidationError } from "./errors.js";
import { moveStock } from "./inventory.js";
import { sendMail } from "./mail.js";
import { charge } from "./payments.js";
import { activeMembership, priceLines } from "./promotions.js";
import { getOrder } from "./orders.js";

/**
 * Places the order in one transaction: reserve stock in product-id order, record the order,
 * charge last.
 * A decline throws and rolls everything back. Returns `{ order, created }`; a retried key
 * returns the first order.
 */
export function placeOrder(
  db,
  user,
  { addressId, cardNumber, couponCode = "", idempotencyKey },
  now = new Date(),
) {
  requireUser(user);
  if (
    !idempotencyKey ||
    typeof idempotencyKey !== "string" ||
    idempotencyKey.length > 100
  )
    throw new ValidationError(
      "Missing checkout key; reload the page and try again.",
    );
  const result = transaction(db, () => {
    const existing = db
      .prepare(
        "SELECT id FROM orders WHERE user_id = ? AND idempotency_key = ?",
      )
      .get(user.id, idempotencyKey);
    if (existing) return { orderId: existing.id, created: false };
    const address = ownedAddress(db, user, addressId);
    const cart = findCart(db, { user });
    const lines = cartLines(db, cart);
    if (!lines.length) throw new ValidationError("Your cart is empty.");
    const member = activeMembership(db, user, now);
    for (const line of lines) {
      if (line.members_only && !member)
        throw new PermissionDenied(`${line.name} is for members only.`);
    }
    const totals = priceLines(db, lines, user, couponCode, now);
    const policy = db
      .prepare("SELECT version FROM return_policies WHERE is_active = 1")
      .get();
    if (!policy)
      throw new Conflict("Checkout is closed: no active return policy.");
    const number = `VUE-${String(
      db.prepare("SELECT COUNT(*) + 1001 AS next FROM orders").get().next,
    )}`;
    const { lastInsertRowid } = db
      .prepare(
        `
          INSERT INTO orders (
            number, user_id, idempotency_key, status, subtotal_cents, discount_cents,
            shipping_cents, total_cents, coupon_code, policy_version, shipping_address,
            payment_reference, created_at
          )
          VALUES (?, ?, ?, 'placed', ?, ?, ?, ?, ?, ?, ?, 'PENDING', ?)
        `,
      )
      .run(
        number,
        user.id,
        idempotencyKey,
        totals.subtotal_cents,
        totals.discount_cents,
        totals.shipping_cents,
        totals.total_cents,
        totals.coupon?.code ?? null,
        policy.version,
        formatAddress(address),
        nowIso(now),
      );
    const orderId = Number(lastInsertRowid);
    for (const line of lines) {
      moveStock(db, line.product_id, -line.quantity, "sale", orderId);
      db.prepare(
        `
          INSERT INTO order_items (order_id, product_id, name, unit_price_cents, quantity)
        ` + "VALUES (?, ?, ?, ?, ?)",
      ).run(
        orderId,
        line.product_id,
        line.name,
        line.unit_price_cents,
        line.quantity,
      );
    }
    if (totals.coupon) {
      db.prepare(
        "UPDATE coupons SET times_used = times_used + 1 WHERE id = ?",
      ).run(totals.coupon.id);
      db.prepare(
        `
          INSERT INTO coupon_redemptions (coupon_id, user_id, order_id)
          VALUES (?, ?, ?)
        `,
      ).run(totals.coupon.id, user.id, orderId);
    }
    db.prepare(
      "INSERT INTO shipments (order_id, status) VALUES (?, 'pending')",
    ).run(orderId);
    db.prepare(
      `
        INSERT INTO tracking_events (order_id, status, note, created_at)
        VALUES (?, 'pending',
      ` + "'Order placed', ?)",
    ).run(orderId, nowIso(now));
    db.prepare("DELETE FROM cart_items WHERE cart_id = ?").run(cart.id);
    const reference = charge(
      db,
      cardNumber,
      totals.total_cents,
      `Order ${number}`,
    );
    db.prepare("UPDATE orders SET payment_reference = ? WHERE id = ?").run(
      reference,
      orderId,
    );
    return { orderId, created: true };
  });
  const order = getOrder(db, user, result.orderId);
  if (result.created) {
    sendMail(
      db,
      user.email,
      `Order ${order.number} confirmed`,
      `Thanks for your order. Total paid: ${formatMoney(order.total_cents)}.`,
    );
  }
  return { order, created: result.created };
}

function formatAddress(address) {
  return [
    address.full_name,
    address.line1,
    `${address.postal_code} ${address.city}`,
    address.country,
  ].join(", ");
}
