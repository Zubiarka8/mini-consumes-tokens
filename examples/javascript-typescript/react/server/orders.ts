import {
  all,
  HttpError,
  iso,
  one,
  run,
  transaction,
  type Database,
  type Row,
} from "./db.ts";
import type { User } from "./accounts.ts";
import { moveStock } from "./catalog.ts";
import { cartId, cartLines, emptyCart } from "./cart.ts";
import { activeMembership, priceCart, redeemCoupon } from "./promotions.ts";
import {
  gateway as defaultGateway,
  type SimulatedGateway,
} from "./payments.ts";

export type ShipmentStatus =
  "pending" | "packed" | "in_transit" | "delivered" | "cancelled";
export interface CheckoutInput {
  addressId: number;
  cardNumber: string;
  couponCode?: string;
  idempotencyKey: string;
}

export const NEXT_STATUS: Record<ShipmentStatus, ShipmentStatus[]> = {
  pending: ["packed", "cancelled"],
  packed: ["in_transit", "cancelled"],
  in_transit: ["delivered"],
  delivered: [],
  cancelled: [],
};

export function activePolicy(db: Database): Row {
  const policy = one(db, "SELECT * FROM return_policies WHERE is_active = 1");
  if (!policy)
    throw new HttpError(503, "No active return policy; checkout is closed.");
  return policy;
}

/**
 * One transaction: reserve stock in product-id order, record the order, charge last.
 * A decline throws and rolls everything back; a retried idempotency key returns the first order.
 */
export function placeOrder(
  db: Database,
  user: User,
  input: CheckoutInput,
  gateway: SimulatedGateway = defaultGateway,
  at = new Date(),
): { order: Row; created: boolean } {
  const key = String(input.idempotencyKey ?? "").trim();
  if (!key)
    throw new HttpError(400, "Missing checkout form key; reload the page.");
  const existing = one(
    db,
    "SELECT number FROM orders WHERE user_id = ? AND idempotency_key = ?",
    user.id,
    key,
  );
  if (existing)
    return { order: getOrder(db, user, existing.number), created: false };
  const number = transaction(db, () => {
    const lines = cartLines(db, cartId(db, { user }, false));
    if (!lines.length) throw new HttpError(400, "Your cart is empty.");
    const address = one(
      db,
      "SELECT * FROM addresses WHERE id = ? AND user_id = ?",
      Number(input.addressId),
      user.id,
    );
    if (!address)
      throw new HttpError(400, "Choose one of your saved addresses.");
    if (
      lines.some((line) => line.membersOnly) &&
      !activeMembership(db, user, at)
    ) {
      throw new HttpError(
        403,
        "Your cart has members-only items; join a plan first.",
      );
    }
    const subtotal = lines.reduce(
      (sum, line) => sum + line.priceCents * line.quantity,
      0,
    );
    const quote = priceCart(db, user, subtotal, input.couponCode ?? "", at);
    const orderId = run(
      db,
      `
        INSERT INTO orders (
          number, user_id, status, subtotal_cents, discount_cents, shipping_cents,
          total_cents, coupon_code, policy_version, address, idempotency_key, created_at
        )
        VALUES ('pending', ?, 'placed', ?, ?, ?, ?, ?, ?, ?, ?, ?)
      `,
      user.id,
      quote.subtotalCents,
      quote.discountCents,
      quote.shippingCents,
      quote.totalCents,
      quote.couponCode,
      activePolicy(db).version,
      formatAddress(address),
      key,
      iso(at),
    );
    const number = `ORD-${String(orderId).padStart(5, "0")}`;
    db.prepare("UPDATE orders SET number = ? WHERE id = ?").run(
      number,
      orderId,
    );
    for (const line of lines) {
      moveStock(db, line.productId, -line.quantity, "sale", number, at);
      run(
        db,
        `
          INSERT INTO order_lines (
            order_id, product_id, product_name, unit_price_cents, quantity
          )
          VALUES (?, ?, ?, ?, ?)
        `,
        orderId,
        line.productId,
        line.name,
        line.priceCents,
        line.quantity,
      );
    }
    if (quote.couponCode) redeemCoupon(db, quote.couponCode, user, orderId);
    run(
      db,
      "INSERT INTO shipments (order_id, status) VALUES (?, 'pending')",
      orderId,
    );
    track(db, orderId, "pending", "Order placed", at);
    emptyCart(db, { user });
    const reference = gateway.charge(
      input.cardNumber,
      quote.totalCents,
      number,
    );
    run(
      db,
      `
        INSERT INTO payments (order_id, kind, amount_cents, reference)
        VALUES (?, 'charge', ?, ?)
      `,
      orderId,
      quote.totalCents,
      reference,
    );
    return number;
  });
  // After commit, so a rolled-back checkout never sends mail.
  sendEmail(
    db,
    user.email,
    `Order ${number} confirmed`,
    `Thanks, ${user.name}. We are preparing order ${number}.`,
    at,
  );
  return { order: getOrder(db, user, number), created: true };
}

/** Customers see their own orders; support and managers see all; another customer's gets 403. */
export function getOrder(db: Database, user: User, number: string): Row {
  const order = one(
    db,
    `
      SELECT orders.*,
        users.email,
        shipments.status AS shipment_status,
        shipments.tracking_number
      FROM orders
      JOIN users ON users.id = orders.user_id
      JOIN shipments ON shipments.order_id = orders.id
      WHERE number = ?
    `,
    number,
  );
  if (!order) throw new HttpError(404, "Order not found.");
  if (user.role === "customer" && order.user_id !== user.id)
    throw new HttpError(403, "That order belongs to another account.");
  const lines = all(
    db,
    "SELECT * FROM order_lines WHERE order_id = ? ORDER BY id",
    order.id,
  );
  const events = all(
    db,
    `
      SELECT status,
        note,
        created_at
      FROM tracking_events
      WHERE order_id = ?
      ORDER BY id
    `,
    order.id,
  );
  const returns = all(
    db,
    "SELECT * FROM return_requests WHERE order_id = ? ORDER BY id",
    order.id,
  ).map((request) => ({
    ...request,
    lines: all(
      db,
      `
        SELECT order_line_id,
          quantity
        FROM return_lines
        WHERE request_id = ?
      `,
      request.id,
    ),
  }));
  const deadline = returnDeadline(db, order);
  return {
    ...order,
    lines,
    events,
    returns,
    returnDeadline: deadline && iso(deadline),
  };
}

export function listOrders(
  db: Database,
  user: User,
  filters: { q?: string; status?: string } = {},
): Row[] {
  const where = user.role === "customer" ? ["orders.user_id = ?"] : ["1 = 1"];
  const params: any[] = user.role === "customer" ? [user.id] : [];
  if (filters.q?.trim()) {
    where.push("(orders.number LIKE ? OR users.email LIKE ?)");
    params.push(`%${filters.q.trim()}%`, `%${filters.q.trim()}%`);
  }
  if (filters.status) {
    where.push("shipments.status = ?");
    params.push(filters.status);
  }
  return all(
    db,
    `
      SELECT orders.number,
        orders.status,
        orders.total_cents,
        orders.created_at,
        users.email,
        shipments.status AS shipment_status
      FROM orders
      JOIN users ON users.id = orders.user_id
      JOIN shipments ON shipments.order_id = orders.id
      WHERE ${where.join(" AND ")}
      ORDER BY orders.id DESC
    `,
    ...params,
  );
}

export function cancelOrder(
  db: Database,
  user: User,
  number: string,
  gateway: SimulatedGateway = defaultGateway,
  at = new Date(),
) {
  transaction(db, () => {
    const order = getOrder(db, user, number);
    if (user.role === "support")
      throw new HttpError(403, "Support cannot cancel orders.");
    if (
      !NEXT_STATUS[order.shipment_status as ShipmentStatus].includes(
        "cancelled",
      )
    ) {
      throw new HttpError(409, "Orders can only be cancelled before dispatch.");
    }
    for (const line of order.lines)
      moveStock(db, line.product_id, line.quantity, "cancellation", number, at);
    refund(db, order, order.total_cents - order.refunded_cents, gateway);
    db.prepare("UPDATE orders SET status = 'cancelled' WHERE id = ?").run(
      order.id,
    );
    setShipment(db, order.id, "cancelled", "Cancelled; payment refunded", at);
  });
  return getOrder(db, user, number);
}

export function advanceShipment(
  db: Database,
  user: User,
  number: string,
  status: ShipmentStatus,
  note = "",
  at = new Date(),
) {
  if (status === "cancelled")
    throw new HttpError(400, "Use order cancellation to cancel a shipment.");
  transaction(db, () => {
    const order = getOrder(db, user, number);
    if (
      !NEXT_STATUS[order.shipment_status as ShipmentStatus].includes(status)
    ) {
      throw new HttpError(
        409,
        `A shipment cannot move from ${order.shipment_status} to ${status}.`,
      );
    }
    if (status === "in_transit") {
      db.prepare(
        "UPDATE shipments SET tracking_number = ? WHERE order_id = ?",
      ).run(`TRK${String(order.id).padStart(8, "0")}`, order.id);
    }
    if (status === "delivered")
      db.prepare("UPDATE orders SET status = 'delivered' WHERE id = ?").run(
        order.id,
      );
    setShipment(
      db,
      order.id,
      status,
      note || `Shipment ${status.replace("_", " ")}`,
      at,
    );
  });
  return getOrder(db, user, number);
}

export function returnDeadline(db: Database, order: Row): Date | null {
  const delivered = one(
    db,
    `
      SELECT created_at
      FROM tracking_events
      WHERE order_id = ? AND status = 'delivered'
    `,
    order.id,
  );
  const policy = one(
    db,
    "SELECT window_days FROM return_policies WHERE version = ?",
    order.policy_version,
  );
  return delivered && policy
    ? new Date(
        Date.parse(delivered.created_at) + policy.window_days * 86_400_000,
      )
    : null;
}

/** `quantities` maps order line ids to units; lines left out or at zero stay with the customer. */
export function requestReturn(
  db: Database,
  user: User,
  number: string,
  quantities: Record<string, number>,
  reason: string,
  at = new Date(),
): Row {
  return transaction(db, () => {
    const order = getOrder(db, user, number);
    if (order.user_id !== user.id)
      throw new HttpError(403, "Only the customer can request a return.");
    if (order.status !== "delivered")
      throw new HttpError(409, "Only delivered orders can be returned.");
    const deadline = returnDeadline(db, order);
    if (!deadline || at > deadline)
      throw new HttpError(
        409,
        `The return window of policy v${order.policy_version} has closed.`,
      );
    if (!String(reason ?? "").trim())
      throw new HttpError(400, "Tell us why you are returning the items.");
    const chosen: [Row, number][] = [];
    for (const line of order.lines) {
      const quantity = Number(quantities[line.id] ?? 0);
      const open =
        line.quantity - line.returned_quantity - pendingQuantity(db, line.id);
      if (!Number.isInteger(quantity) || quantity < 0 || quantity > open) {
        throw new HttpError(
          400,
          `You can return at most ${open} of ${line.product_name}.`,
        );
      }
      if (quantity) chosen.push([line, quantity]);
    }
    if (!chosen.length)
      throw new HttpError(400, "Choose at least one item to return.");
    const id = run(
      db,
      `
        INSERT INTO return_requests (order_id, policy_version, reason, status)
        VALUES (?, ?, ?,
      ` + "'requested')",
      order.id,
      order.policy_version,
      reason.trim(),
    );
    for (const [line, quantity] of chosen) {
      run(
        db,
        `
          INSERT INTO return_lines (request_id, order_line_id, quantity)
          VALUES (?, ?, ?)
        `,
        id,
        line.id,
        quantity,
      );
    }
    return one(db, "SELECT * FROM return_requests WHERE id = ?", id) as Row;
  });
}

/**
 * Pays back the goods' share of what was charged: discounts pro rata, minus the restocking fee,
 * never above the balance.
 */
export function refundAmount(
  order: Row,
  lines: [Row, number][],
  restockingFeePercent: number,
): number {
  const goods = lines.reduce(
    (sum, [line, quantity]) => sum + line.unit_price_cents * quantity,
    0,
  );
  const paidShare = order.subtotal_cents
    ? (order.subtotal_cents - order.discount_cents) / order.subtotal_cents
    : 0;
  const amount = Math.round(
    (goods * paidShare * (100 - restockingFeePercent)) / 100,
  );
  return Math.min(amount, order.total_cents - order.refunded_cents);
}

export function decideReturn(
  db: Database,
  requestId: number,
  approve: boolean,
  gateway: SimulatedGateway = defaultGateway,
  at = new Date(),
): Row {
  return transaction(db, () => {
    const request = one(
      db,
      "SELECT * FROM return_requests WHERE id = ?",
      requestId,
    );
    if (!request) throw new HttpError(404, "Return not found.");
    if (request.status !== "requested")
      throw new HttpError(409, "This return was already processed.");
    if (!approve) {
      db.prepare(
        "UPDATE return_requests SET status = 'rejected' WHERE id = ?",
      ).run(requestId);
      return one(
        db,
        "SELECT * FROM return_requests WHERE id = ?",
        requestId,
      ) as Row;
    }
    const order = one(
      db,
      "SELECT * FROM orders WHERE id = ?",
      request.order_id,
    ) as Row;
    const lines = all(
      db,
      `
        SELECT order_lines.*,
          return_lines.quantity AS return_quantity
        FROM return_lines
        JOIN order_lines ON order_lines.id = return_lines.order_line_id
        WHERE request_id = ?
        ORDER BY order_lines.product_id
      `,
      requestId,
    );
    const policy = one(
      db,
      "SELECT * FROM return_policies WHERE version = ?",
      request.policy_version,
    ) as Row;
    const amount = refundAmount(
      order,
      lines.map((line) => [line, line.return_quantity]),
      policy.restocking_fee_percent,
    );
    for (const line of lines) {
      moveStock(
        db,
        line.product_id,
        line.return_quantity,
        "return",
        order.number,
        at,
      );
      db.prepare(
        `
          UPDATE order_lines
          SET returned_quantity = returned_quantity + ?
          WHERE id = ?
        `,
      ).run(line.return_quantity, line.id);
    }
    if (amount > 0) refund(db, order, amount, gateway);
    db.prepare(
      `
        UPDATE return_requests
        SET status = 'refunded',
          refund_cents = ?
        WHERE id = ?
      `,
    ).run(amount, requestId);
    return one(
      db,
      "SELECT * FROM return_requests WHERE id = ?",
      requestId,
    ) as Row;
  });
}

export function listReturns(db: Database, status = "requested"): Row[] {
  return all(
    db,
    `
      SELECT return_requests.*,
        orders.number
      FROM return_requests
      JOIN orders ON orders.id = return_requests.order_id
      WHERE return_requests.status = ?
      ORDER BY id
    `,
    status,
  );
}

export function outbox(db: Database): Row[] {
  return all(
    db,
    "SELECT recipient, subject, body FROM outbox_emails ORDER BY id",
  );
}

function pendingQuantity(db: Database, lineId: number): number {
  return (
    one(
      db,
      `
        SELECT COALESCE(SUM(quantity), 0) AS n
        FROM return_lines
        JOIN return_requests ON return_requests.id = request_id
        WHERE order_line_id = ? AND status = 'requested'
      `,
      lineId,
    ) as Row
  ).n;
}

function refund(
  db: Database,
  order: Row,
  amountCents: number,
  gateway: SimulatedGateway,
): void {
  const charge = one(
    db,
    `
      SELECT reference
      FROM payments
      WHERE order_id = ? AND kind = 'charge'
    `,
    order.id,
  );
  if (!charge || amountCents <= 0) return;
  run(
    db,
    `
      INSERT INTO payments (order_id, kind, amount_cents, reference)
      VALUES (?, 'refund', ?, ?)
    `,
    order.id,
    amountCents,
    gateway.refund(charge.reference, amountCents),
  );
  db.prepare(
    "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?",
  ).run(amountCents, order.id);
}

function setShipment(
  db: Database,
  orderId: number,
  status: ShipmentStatus,
  note: string,
  at: Date,
): void {
  db.prepare("UPDATE shipments SET status = ? WHERE order_id = ?").run(
    status,
    orderId,
  );
  track(db, orderId, status, note, at);
}

function track(
  db: Database,
  orderId: number,
  status: ShipmentStatus,
  note: string,
  at: Date,
): void {
  run(
    db,
    `
      INSERT INTO tracking_events (order_id, status, note, created_at)
      VALUES (?, ?, ?, ?)
    `,
    orderId,
    status,
    note,
    iso(at),
  );
}

function sendEmail(
  db: Database,
  recipient: string,
  subject: string,
  body: string,
  at: Date,
): void {
  run(
    db,
    `
      INSERT INTO outbox_emails (recipient, subject, body, created_at)
      VALUES (?, ?, ?, ?)
    `,
    recipient,
    subject,
    body,
    iso(at),
  );
}

function formatAddress(address: Row): string {
  return [
    address.full_name,
    address.line1,
    `${address.postal_code} ${address.city}`,
    address.country,
  ].join(", ");
}
