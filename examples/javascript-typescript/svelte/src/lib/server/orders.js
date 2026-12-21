import { transaction } from "./db.js";
import {
  AuthorizationError,
  NotFoundError,
  ValidationError,
} from "./errors.js";
import { moveStock } from "./inventory.js";
import { Outbox } from "./mail.js";
import { recordPayment } from "./payments.js";
import { STAFF_ROLES, recordTransition } from "./shipping.js";

export function listOrders(db, userId) {
  return db
    .prepare(
      "SELECT id, status, total_cents, created_at FROM orders WHERE user_id = ? ORDER BY id DESC",
    )
    .all(userId)
    .map((row) => ({ ...row }));
}

/** Loads an order for a viewer; another customer's order is reported as missing. */
export function getOrder(db, orderId, viewer) {
  const order = db
    .prepare(
      "SELECT o.*, u.email FROM orders o JOIN users u ON u.id = o.user_id WHERE o.id = ?",
    )
    .get(orderId);
  if (
    !order ||
    !viewer ||
    (order.user_id !== viewer.id && !STAFF_ROLES.includes(viewer.role))
  )
    throw new NotFoundError("Order not found.");
  const lines = db
    .prepare("SELECT * FROM order_lines WHERE order_id = ? ORDER BY id")
    .all(orderId)
    .map((row) => ({ ...row }));
  const events = db
    .prepare(
      `SELECT from_status, to_status, created_at
        FROM shipment_events
        WHERE order_id = ?
        ORDER BY id`,
    )
    .all(orderId)
    .map((row) => ({ ...row }));
  const returns = db
    .prepare(
      `SELECT id, status, refund_cents, reason, created_at
        FROM returns
        WHERE order_id = ?
        ORDER BY id`,
    )
    .all(orderId)
    .map((row) => ({ ...row }));
  return { ...order, lines, events, returns };
}

/** Cancels before dispatch: releases stock and refunds everything still held. */
export function cancelOrder(db, orderId, actor, at = new Date()) {
  const order = getOrder(db, orderId, actor);
  if (order.user_id !== actor.id && actor.role !== "manager")
    throw new AuthorizationError("Only the customer or a manager can cancel.");
  if (!["pending", "packed"].includes(order.status))
    throw new ValidationError("Orders can only be cancelled before dispatch.");
  const refund = order.total_cents - order.refunded_cents;
  transaction(db, () => {
    recordTransition(db, order, "cancelled", at);
    for (const line of order.lines)
      moveStock(
        db,
        line.product_id,
        line.quantity,
        "cancellation",
        order.id,
        at,
      );
    db.prepare(
      "UPDATE orders SET refunded_cents = total_cents WHERE id = ?",
    ).run(order.id);
    recordPayment(
      db,
      order.user_id,
      "refund",
      refund,
      `REFUND-${order.id}`,
      order.id,
      at,
    );
  });
  new Outbox(db).send(
    order.email,
    `Order #${order.id} cancelled`,
    `We refunded ${refund} cents.`,
    at,
  );
  return refund;
}

/** Staff search over every order. */
export function searchOrders(db, { q = "", status = "" } = {}, limit = 50) {
  const needle = `%${String(q).trim().toLowerCase()}%`;
  return db
    .prepare(
      `SELECT o.id, o.status, o.total_cents, o.created_at, o.tracking_number, u.email FROM orders o
    JOIN users u ON u.id = o.user_id
      WHERE
        (lower(u.email) LIKE ? OR CAST(o.id AS TEXT) LIKE ?) AND (? = '' OR
        o.status = ?)
    ORDER BY o.id DESC LIMIT ?`,
    )
    .all(needle, needle, status, status, limit)
    .map((row) => ({ ...row }));
}
