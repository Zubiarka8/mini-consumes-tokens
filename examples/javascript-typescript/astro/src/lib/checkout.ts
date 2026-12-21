import { insertId, transaction, type Database } from "./db.ts";
import { ValidationError, ForbiddenError, NotFoundError } from "./errors.ts";
import { formatAddress, listAddresses } from "./accounts.ts";
import { cartId } from "./cart.ts";
import { moveStock } from "./inventory.ts";
import { sendMail } from "./mail.ts";
import { formatPrice } from "./money.ts";
import { loadOrder } from "./orders.ts";
import { gateway as defaultGateway, type PaymentGateway } from "./payments.ts";
import {
  membershipPlan,
  priceQuote,
  redeemCoupon,
  validateCoupon,
} from "./promotions.ts";
import type { Order, User } from "./types.ts";

export interface CheckoutRequest {
  addressId: number;
  cardNumber: string;
  couponCode: string;
  idempotencyKey: string;
}
export interface CheckoutResult {
  order: Order;
  created: boolean;
}

// One transaction: reserve stock in product id order, then charge last so a decline rolls
// everything back.
export function placeOrder(
  db: Database,
  user: User,
  request: CheckoutRequest,
  gateway: PaymentGateway = defaultGateway,
  at: Date = new Date(),
): CheckoutResult {
  if (!request.idempotencyKey)
    throw new ValidationError(
      "The checkout form expired; reload the page and try again.",
    );
  const result = transaction(db, () => {
    const previous = db
      .prepare(
        "SELECT id FROM orders WHERE user_id = ? AND idempotency_key = ?",
      )
      .get(user.id, request.idempotencyKey) as { id: number } | undefined;
    if (previous) return { orderId: previous.id, created: false };
    const address = listAddresses(db, user.id).find(
      (candidate) => candidate.id === request.addressId,
    );
    if (!address)
      throw new NotFoundError("Choose one of your saved addresses.");
    const cart = cartId(db, { userId: user.id, token: null });
    const lines = db
      .prepare(
        `
          SELECT p.id,
            p.name,
            p.price_cents,
            p.stock,
            p.members_only,
            ci.quantity
          FROM cart_items ci
          JOIN products p ON p.id = ci.product_id
          WHERE ci.cart_id = ?
          ORDER BY p.id
        `,
      )
      .all(cart ?? -1) as {
      id: number;
      name: string;
      price_cents: number;
      stock: number;
      members_only: number;
      quantity: number;
    }[];
    if (!lines.length) throw new ValidationError("Your cart is empty.");
    const plan = membershipPlan(db, user.id);
    for (const line of lines) {
      if (line.members_only && !plan)
        throw new ForbiddenError(`${line.name} is for members only.`);
      if (line.quantity > line.stock)
        throw new ValidationError(
          `Only ${line.stock} of ${line.name} left in stock.`,
        );
    }
    const subtotal = lines.reduce(
      (sum, line) => sum + line.price_cents * line.quantity,
      0,
    );
    const coupon = request.couponCode.trim()
      ? validateCoupon(db, request.couponCode, user.id, subtotal, plan, at)
      : null;
    const quote = priceQuote(subtotal, plan, coupon);
    const policy = db
      .prepare("SELECT version FROM return_policies WHERE active = 1")
      .get() as { version: number } | undefined;
    if (!policy)
      throw new ValidationError("Checkout is closed: no active return policy.");
    const orderId = insertId(
      db
        .prepare(
          `
            INSERT INTO orders (
              user_id, status, address, subtotal_cents, discount_cents, shipping_cents,
              total_cents, coupon_code, policy_version, payment_ref, idempotency_key,
              created_at
            )
            VALUES (?, 'pending', ?, ?, ?, ?, ?, ?, ?, '', ?, ?)
          `,
        )
        .run(
          user.id,
          formatAddress(address),
          quote.subtotalCents,
          quote.memberDiscountCents + quote.couponDiscountCents,
          quote.shippingCents,
          quote.totalCents,
          coupon?.code ?? null,
          policy.version,
          request.idempotencyKey,
          at.toISOString(),
        ),
    );
    for (const line of lines) {
      db.prepare(
        `
          INSERT INTO order_lines (order_id, product_id, name, unit_price_cents, quantity)
        ` + "VALUES (?, ?, ?, ?, ?)",
      ).run(orderId, line.id, line.name, line.price_cents, line.quantity);
      moveStock(db, line.id, -line.quantity, "sale", `order ${orderId}`, at);
    }
    if (coupon) redeemCoupon(db, coupon.code, user.id, orderId);
    db.prepare(
      `
        INSERT INTO shipment_events (order_id, status, note, created_at)
        VALUES (?, 'pending',
      ` + "'Order placed', ?)",
    ).run(orderId, at.toISOString());
    db.prepare("DELETE FROM cart_items WHERE cart_id = ?").run(cart);
    const charge = gateway.charge(
      quote.totalCents,
      request.cardNumber,
      `O${orderId}`,
    );
    db.prepare("UPDATE orders SET payment_ref = ? WHERE id = ?").run(
      charge.ref,
      orderId,
    );
    return { orderId, created: true };
  });
  const order = loadOrder(db, result.orderId);
  if (result.created)
    sendMail(
      db,
      user.email,
      `Order #${order.id} confirmed`,
      `Thanks ${user.name}, we charged ${formatPrice(order.totalCents)}.`,
      at,
    );
  return { order, created: result.created };
}
