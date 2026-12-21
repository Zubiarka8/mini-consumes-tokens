import { insert, transaction } from "./db.js";
import {
  AuthorizationError,
  NotFoundError,
  ValidationError,
} from "./errors.js";
import { moveStock } from "./inventory.js";
import { Outbox } from "./mail.js";
import { getOrder } from "./orders.js";
import { recordPayment } from "./payments.js";

export function activePolicy(db) {
  return {
    ...db.prepare("SELECT * FROM return_policies WHERE active = 1").get(),
  };
}

/** Quantity still open for return per line (requested and approved returns
 * count, rejected ones do not).
 */
export function returnableQuantities(db, orderId) {
  const rows = db
    .prepare(
      `SELECT l.id, l.quantity - coalesce((SELECT sum(rl.quantity) FROM return_lines rl
      JOIN returns r ON r.id = rl.return_id
        WHERE rl.line_id = l.id AND r.status != 'rejected'), 0) AS open
    FROM order_lines l WHERE l.order_id = ?`,
    )
    .all(orderId);
  return new Map(rows.map((row) => [row.id, row.open]));
}

export function returnDeadline(order, policy) {
  return new Date(
    new Date(order.delivered_at).getTime() + policy.window_days * 86_400_000,
  );
}

/**
 * Requests a partial return. Refund is pro rata to what each line paid after discounts,
 * minus the restocking fee of the policy stored on the order, never above what is left to refund.
 * @param {Record<number, number>} quantities line id → quantity to return
 */
export function requestReturn(
  db,
  orderId,
  user,
  quantities,
  reason = "",
  at = new Date(),
) {
  const order = getOrder(db, orderId, user);
  if (order.user_id !== user.id)
    throw new AuthorizationError("Only the customer can request a return.");
  if (order.status !== "delivered")
    throw new ValidationError("Returns open once the order is delivered.");
  const policy = db
    .prepare("SELECT * FROM return_policies WHERE id = ?")
    .get(order.policy_id);
  const deadline = returnDeadline(order, policy);
  if (at > deadline)
    throw new ValidationError(
      `The return window closed on ${deadline.toISOString().slice(0, 10)}.`,
    );
  const open = returnableQuantities(db, orderId);
  const picked = order.lines
    .map((line) => [line, Number(quantities[line.id] ?? 0)])
    .filter(([, quantity]) => quantity !== 0);
  if (!picked.length)
    throw new ValidationError("Choose at least one item to return.");
  let gross = 0;
  for (const [line, quantity] of picked) {
    if (
      !Number.isInteger(quantity) ||
      quantity < 0 ||
      quantity > open.get(line.id)
    ) {
      throw new ValidationError(
        `You can return at most ${open.get(line.id)} of ${line.name}.`,
      );
    }
    gross += Math.floor((line.paid_cents * quantity) / line.quantity);
  }
  const pending = db
    .prepare(
      `SELECT coalesce(sum(refund_cents), 0) AS n
        FROM returns
        WHERE order_id = ? AND status = 'requested'`,
    )
    .get(orderId).n;
  const fee = Math.round((gross * policy.restocking_fee_percent) / 100);
  const refund = Math.max(
    0,
    Math.min(gross - fee, order.total_cents - order.refunded_cents - pending),
  );
  return transaction(db, () => {
    const returnId = insert(
      db,
      "INSERT INTO returns (order_id, refund_cents, reason, created_at) VALUES (?, ?, ?, ?)",
      orderId,
      refund,
      String(reason).trim() || "No reason given",
      at.toISOString(),
    );
    for (const [line, quantity] of picked) {
      db.prepare(
        "INSERT INTO return_lines (return_id, line_id, quantity) VALUES (?, ?, ?)",
      ).run(returnId, line.id, quantity);
    }
    return { returnId, refund, fee };
  });
}

/** Manager decision; approval restocks the returned units and refunds. */
export function decideReturn(db, returnId, approve, actor, at = new Date()) {
  if (actor?.role !== "manager")
    throw new AuthorizationError("Only managers decide returns.");
  const outcome = transaction(db, () => {
    const request = db
      .prepare(
        `SELECT r.*, o.user_id, u.email FROM returns r JOIN orders o ON o.id = r.order_id
      JOIN users u ON u.id = o.user_id WHERE r.id = ?`,
      )
      .get(returnId);
    if (!request) throw new NotFoundError("Return not found.");
    if (request.status !== "requested")
      throw new ValidationError("This return was already decided.");
    db.prepare("UPDATE returns SET status = ? WHERE id = ?").run(
      approve ? "approved" : "rejected",
      returnId,
    );
    if (approve) {
      const lines = db
        .prepare(
          `SELECT l.product_id, rl.quantity
            FROM return_lines rl
            JOIN order_lines l ON l.id = rl.line_id
            WHERE rl.return_id = ?`,
        )
        .all(returnId);
      for (const line of lines)
        moveStock(
          db,
          line.product_id,
          line.quantity,
          "return",
          request.order_id,
          at,
        );
      db.prepare(
        "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?",
      ).run(request.refund_cents, request.order_id);
      recordPayment(
        db,
        request.user_id,
        "refund",
        request.refund_cents,
        `RETURN-${returnId}`,
        request.order_id,
        at,
      );
    }
    return request;
  });
  new Outbox(db).send(
    outcome.email,
    `Return #${returnId} ${approve ? "approved" : "rejected"}`,
    `Order #${outcome.order_id}.`,
    at,
  );
}

export function pendingReturns(db) {
  return db
    .prepare(
      `SELECT r.id, r.order_id, r.refund_cents, r.reason, u.email
        FROM returns r
        JOIN orders o ON o.id = r.order_id
    JOIN users u ON u.id = o.user_id WHERE r.status = 'requested' ORDER BY r.id`,
    )
    .all()
    .map((row) => ({ ...row }));
}

export function listPolicies(db) {
  return db
    .prepare(
      `SELECT p.*, (SELECT count(*) FROM orders o WHERE o.policy_id = p.id) AS orders
    FROM return_policies p ORDER BY p.version DESC`,
    )
    .all()
    .map((row) => ({ ...row }));
}

/**
 * Publishes a new policy version. Versions are never edited (a trigger enforces it), so every
 * order keeps the terms of the version it was placed under. @returns {{ id:
 * number, version: number }}
 */
export function publishPolicy(
  db,
  { windowDays = "", feePercent = "" },
  actor,
  activate = true,
) {
  if (actor?.role !== "manager")
    throw new AuthorizationError("Only managers manage return policies.");
  const window = Number(String(windowDays).trim() || NaN);
  const fee = Number(String(feePercent).trim() || NaN);
  /** @type {Record<string, string>} */
  const fields = {};
  if (!Number.isInteger(window) || window < 1 || window > 365)
    fields.windowDays = "Use a whole number of days from 1 to 365.";
  if (!Number.isInteger(fee) || fee < 0 || fee > 50)
    fields.feePercent = "Use a whole percentage from 0 to 50.";
  if (Object.keys(fields).length)
    throw new ValidationError("Check the highlighted fields.", fields);
  return transaction(db, () => {
    const current = db
      .prepare(
        "SELECT window_days, restocking_fee_percent FROM return_policies WHERE active = 1",
      )
      .get();
    if (
      current &&
      current.window_days === window &&
      current.restocking_fee_percent === fee
    ) {
      throw new ValidationError("The active policy already has these terms.");
    }
    const version = db
      .prepare("SELECT coalesce(max(version), 0) + 1 AS v FROM return_policies")
      .get().v;
    const id = insert(
      db,
      `INSERT INTO return_policies (version, window_days, restocking_fee_percent, active)
        VALUES (?, ?, ?, 0)`,
      version,
      window,
      fee,
    );
    if (activate) activatePolicy(db, id, actor);
    return { id, version };
  });
}

/** Makes one version the policy for new orders; exactly one is active at a time. */
export function activatePolicy(db, policyId, actor) {
  if (actor?.role !== "manager")
    throw new AuthorizationError("Only managers manage return policies.");
  transaction(db, () => {
    if (!db.prepare("SELECT 1 FROM return_policies WHERE id = ?").get(policyId))
      throw new NotFoundError("Policy not found.");
    db.prepare("UPDATE return_policies SET active = 0 WHERE active = 1").run();
    db.prepare("UPDATE return_policies SET active = 1 WHERE id = ?").run(
      policyId,
    );
  });
}
