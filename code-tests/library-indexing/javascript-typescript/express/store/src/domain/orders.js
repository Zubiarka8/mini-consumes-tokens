import { isStaff, requireRole, requireUser } from "./accounts.js";
import { nowIso, transaction } from "./db.js";
import { Conflict, NotFound, ValidationError } from "./errors.js";
import { moveStock } from "./inventory.js";
import { refund } from "./payments.js";
import { validateOrderFilter } from "../shared/validation.js";

export const SHIPMENT_FLOW = {
  pending: ["packed", "cancelled"],
  packed: ["in_transit", "cancelled"],
  in_transit: ["delivered"],
  delivered: [],
  cancelled: [],
};

export function listOrders(db, user, { status = "", q = "" } = {}) {
  requireUser(user);
  const errors = validateOrderFilter({ q, status });
  if (Object.keys(errors).length)
    throw new ValidationError("Please fix the highlighted fields.", errors);
  const where = isStaff(user) ? ["1 = 1"] : ["orders.user_id = ?"];
  const params = isStaff(user) ? [] : [user.id];
  if (status) {
    where.push("shipments.status = ?");
    params.push(status);
  }
  if (q.trim()) {
    where.push("(orders.number LIKE ? OR users.email LIKE ?)");
    params.push(`%${q.trim()}%`, `%${q.trim()}%`);
  }
  return db
    .prepare(
      `
        SELECT orders.id,
          orders.number,
          orders.status,
          orders.total_cents,
          orders.created_at,
          users.email,
          shipments.status AS shipment_status
        FROM orders
        JOIN shipments ON shipments.order_id = orders.id
        JOIN users ON users.id = orders.user_id
        WHERE ${where.join(" AND ")}
        ORDER BY orders.id DESC
      `,
    )
    .all(...params);
}

// Another customer's order answers 404 so order ids cannot be probed.
export function getOrder(db, user, orderId) {
  requireUser(user);
  const order = db
    .prepare(
      `
        SELECT orders.*,
          users.email
        FROM orders
        JOIN users ON users.id = orders.user_id
        WHERE orders.id = ?
      `,
    )
    .get(orderId);
  if (!order || (order.user_id !== user.id && !isStaff(user)))
    throw new NotFound("Order not found.");
  return {
    ...order,
    items: db
      .prepare(
        `
          SELECT id,
            product_id,
            name,
            unit_price_cents,
            quantity,
            returned_quantity
          FROM
        ` + "order_items WHERE order_id = ? ORDER BY id",
      )
      .all(order.id),
    shipment: db
      .prepare(
        `
          SELECT status,
            tracking_number,
            delivered_at
          FROM shipments
          WHERE order_id = ?
        `,
      )
      .get(order.id),
    events: db
      .prepare(
        `
          SELECT status,
            note,
            created_at
          FROM tracking_events
          WHERE order_id = ?
          ORDER BY id
        `,
      )
      .all(order.id),
    returns: db
      .prepare(
        `
          SELECT id,
            status,
            reason,
            refund_cents,
            created_at
          FROM returns
          WHERE order_id = ?
        ` + "ORDER BY id",
      )
      .all(order.id),
    policy: db
      .prepare(
        `
          SELECT version,
            window_days,
            restocking_fee_percent,
            summary
          FROM return_policies
        ` + "WHERE version = ?",
      )
      .get(order.policy_version),
  };
}

export function advanceShipment(
  db,
  user,
  orderId,
  status,
  note = "",
  now = new Date(),
) {
  requireRole(user, "support", "manager");
  if (typeof note !== "string" || note.length > 200)
    throw new ValidationError(
      "A shipment note is text of at most 200 characters.",
    );
  const order = getOrder(db, user, orderId);
  if (status === "cancelled") return cancelOrder(db, user, orderId, now);
  return transaction(db, () => {
    moveShipment(
      db,
      order,
      status,
      note || `Marked ${status.replace("_", " ")}`,
      now,
    );
    return getOrder(db, user, orderId);
  });
}

function moveShipment(db, order, status, note, now) {
  const allowed = SHIPMENT_FLOW[order.shipment.status] ?? [];
  if (!allowed.includes(status))
    throw new Conflict(
      `Cannot move a ${order.shipment.status} shipment to ${status}.`,
    );
  const tracking =
    status === "in_transit"
      ? `TRK${String(order.id).padStart(8, "0")}`
      : order.shipment.tracking_number;
  db.prepare(
    `
      UPDATE shipments
      SET status = ?,
        tracking_number = ?,
        delivered_at = ?
      WHERE order_id = ?
    `,
  ).run(
    status,
    tracking,
    status === "delivered" ? nowIso(now) : order.shipment.delivered_at,
    order.id,
  );
  db.prepare(
    `
      INSERT INTO tracking_events (order_id, status, note, created_at)
      VALUES (?, ?, ?, ?)
    `,
  ).run(order.id, status, note, nowIso(now));
}

// Customers cancel their own orders; staff may cancel any. Only before dispatch.
export function cancelOrder(db, user, orderId, now = new Date()) {
  const order = getOrder(db, user, orderId);
  if (order.status === "cancelled")
    throw new Conflict("This order is already cancelled.");
  if (!SHIPMENT_FLOW[order.shipment.status].includes("cancelled"))
    throw new Conflict("Orders can only be cancelled before dispatch.");
  return transaction(db, () => {
    for (const item of order.items)
      moveStock(db, item.product_id, item.quantity, "cancellation", order.id);
    const amount = order.total_cents - order.refunded_cents;
    refund(db, amount, `Cancellation of ${order.number}`);
    db.prepare(
      `
        UPDATE orders
        SET status = 'cancelled',
          refunded_cents = refunded_cents + ?
        WHERE id = ?
      `,
    ).run(amount, order.id);
    moveShipment(db, order, "cancelled", "Order cancelled", now);
    return getOrder(db, user, orderId);
  });
}

export function shipmentStatuses() {
  return Object.keys(SHIPMENT_FLOW);
}

export function assertPositive(
  quantity,
  message = "Quantity must be a positive whole number.",
) {
  if (!Number.isInteger(quantity) || quantity < 1)
    throw new ValidationError(message);
}
