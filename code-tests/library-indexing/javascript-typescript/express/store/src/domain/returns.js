import { percentOf } from "../shared/money.js";
import { requireRole } from "./accounts.js";
import { nowIso, transaction } from "./db.js";
import { Conflict, NotFound, ValidationError } from "./errors.js";
import { moveStock } from "./inventory.js";
import { assertPositive, getOrder } from "./orders.js";
import { refund } from "./payments.js";
import { validateReturn, wholeNumber } from "../shared/validation.js";

// Refund share of a line: pro rata to the order discount, minus the stored policy's restocking fee.
export function lineRefund(order, item, quantity) {
  const gross = item.unit_price_cents * quantity;
  const paidShare = order.subtotal_cents
    ? Math.round(
        (gross * (order.subtotal_cents - order.discount_cents)) /
          order.subtotal_cents,
      )
    : 0;
  return paidShare - percentOf(paidShare, order.policy.restocking_fee_percent);
}

export function requestReturn(
  db,
  user,
  orderId,
  { lines = [], reason = "" },
  now = new Date(),
) {
  const order = getOrder(db, user, orderId);
  if (order.user_id !== user.id) throw new NotFound("Order not found.");
  if (order.shipment.status !== "delivered")
    throw new Conflict("Returns open once the order is delivered.");
  const deadline =
    new Date(order.shipment.delivered_at).getTime() +
    order.policy.window_days * 86_400_000;
  if (now.getTime() > deadline)
    throw new Conflict(
      `The ${order.policy.window_days}-day return window has closed.`,
    );
  const quantities = {};
  for (const line of Array.isArray(lines) ? lines : []) {
    if (!order.items.some((item) => item.id === Number(line?.itemId)))
      throw new NotFound("That item is not part of this order.");
    quantities[Number(line.itemId)] = line.quantity;
  }
  const errors = validateReturn({ reason, quantities }, order.items);
  if (Object.keys(errors).length)
    throw new ValidationError("Please fix the highlighted fields.", errors);
  const wanted = Object.entries(quantities)
    .map(([itemId, quantity]) => ({ itemId, quantity: wholeNumber(quantity) }))
    .filter((line) => line.quantity > 0);
  return transaction(db, () => {
    let total = 0;
    const { lastInsertRowid } = db
      .prepare(
        `
          INSERT INTO returns (order_id, status, reason, refund_cents, created_at)
          VALUES (?,
        ` + "'requested', ?, 0, ?)",
      )
      .run(order.id, reason.trim(), nowIso(now));
    const returnId = Number(lastInsertRowid);
    for (const line of wanted) {
      const item = order.items.find(
        (candidate) => candidate.id === Number(line.itemId),
      );
      const quantity = Number(line.quantity);
      if (!item) throw new NotFound("That item is not part of this order.");
      assertPositive(quantity);
      if (quantity > item.quantity - item.returned_quantity)
        throw new ValidationError(
          `You can return at most ${item.quantity - item.returned_quantity} of ${item.name}.`,
        );
      db.prepare(
        `
          UPDATE order_items
          SET returned_quantity = returned_quantity + ?
          WHERE id = ?
        `,
      ).run(quantity, item.id);
      db.prepare(
        `
          INSERT INTO return_items (return_id, order_item_id, quantity)
          VALUES (?, ?, ?)
        `,
      ).run(returnId, item.id, quantity);
      total += lineRefund(order, item, quantity);
    }
    const refundable =
      order.total_cents - order.refunded_cents - pendingRefunds(db, order.id);
    db.prepare("UPDATE returns SET refund_cents = ? WHERE id = ?").run(
      Math.min(total, Math.max(refundable, 0)),
      returnId,
    );
    return getOrder(db, user, orderId);
  });
}

function pendingRefunds(db, orderId) {
  return db
    .prepare(
      `
        SELECT COALESCE(SUM(refund_cents), 0) AS cents
        FROM returns
        WHERE order_id = ? AND
      ` + "status = 'requested'",
    )
    .get(orderId).cents;
}

export function listReturns(db, user, status = "requested") {
  requireRole(user, "manager");
  return db
    .prepare(
      `
        SELECT returns.id,
          returns.status,
          returns.reason,
          returns.refund_cents,
          orders.id AS order_id,
          orders.number
        FROM returns
        JOIN orders ON orders.id = returns.order_id
        WHERE (? = '' OR returns.status = ?)
        ORDER BY returns.id
      `,
    )
    .all(status, status);
}

// Approval restocks and refunds; rejection frees the quantities for a later request.
export function decideReturn(db, user, returnId, approve) {
  requireRole(user, "manager");
  return transaction(db, () => {
    const request = db
      .prepare("SELECT * FROM returns WHERE id = ?")
      .get(returnId);
    if (!request) throw new NotFound("Return not found.");
    if (request.status !== "requested")
      throw new Conflict("This return has already been decided.");
    const items = db
      .prepare(
        `
          SELECT return_items.quantity,
            order_items.id,
            order_items.product_id
          FROM return_items
          JOIN order_items ON order_items.id = return_items.order_item_id
          WHERE return_id = ?
        `,
      )
      .all(returnId);
    if (approve) {
      for (const item of items)
        moveStock(
          db,
          item.product_id,
          item.quantity,
          "return",
          request.order_id,
        );
      refund(db, request.refund_cents, `Return ${returnId}`);
      db.prepare(
        "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?",
      ).run(request.refund_cents, request.order_id);
    } else {
      for (const item of items)
        db.prepare(
          `
            UPDATE order_items
            SET returned_quantity = returned_quantity - ?
            WHERE id = ?
          `,
        ).run(item.quantity, item.id);
    }
    db.prepare(
      "UPDATE returns SET status = ?, decided_by = ? WHERE id = ?",
    ).run(approve ? "approved" : "rejected", user.id, returnId);
    return db
      .prepare("SELECT id, status, refund_cents FROM returns WHERE id = ?")
      .get(returnId);
  });
}
