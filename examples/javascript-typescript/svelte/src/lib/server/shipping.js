import { transaction } from "./db.js";
import {
  AuthorizationError,
  NotFoundError,
  ValidationError,
} from "./errors.js";

/** @typedef {'pending' | 'packed' | 'in_transit' | 'delivered' | 'cancelled'} ShipmentStatus */

export const TRANSITIONS = {
  pending: ["packed", "cancelled"],
  packed: ["in_transit", "cancelled"],
  in_transit: ["delivered"],
  delivered: [],
  cancelled: [],
};

export const STAFF_ROLES = ["support", "manager"];

export function assertTransition(from, to) {
  if (!TRANSITIONS[from]?.includes(to))
    throw new ValidationError(`An order cannot move from ${from} to ${to}.`);
}

export function trackingNumber(orderId) {
  return `TRK${String(orderId).padStart(8, "0")}`;
}

/** Applies a checked status change and writes its tracking event. Callers own the transaction. */
export function recordTransition(db, order, to, at = new Date()) {
  assertTransition(order.status, to);
  const tracking =
    to === "in_transit" ? trackingNumber(order.id) : order.tracking_number;
  const deliveredAt =
    to === "delivered" ? at.toISOString() : order.delivered_at;
  db.prepare(
    "UPDATE orders SET status = ?, tracking_number = ?, delivered_at = ? WHERE id = ?",
  ).run(to, tracking, deliveredAt, order.id);
  db.prepare(
    `INSERT INTO shipment_events (order_id, from_status, to_status, created_at)
      VALUES (?, ?, ?, ?)`,
  ).run(order.id, order.status, to, at.toISOString());
}

/** Staff move an order forward; cancellation goes through cancelOrder so stock and money follow. */
export function advanceShipment(db, orderId, to, actor, at = new Date()) {
  if (!STAFF_ROLES.includes(actor?.role)) throw new AuthorizationError();
  if (to === "cancelled")
    throw new ValidationError("Use cancel to stop an order.");
  transaction(db, () => {
    const order = db.prepare("SELECT * FROM orders WHERE id = ?").get(orderId);
    if (!order) throw new NotFoundError("Order not found.");
    recordTransition(db, order, to, at);
  });
}
