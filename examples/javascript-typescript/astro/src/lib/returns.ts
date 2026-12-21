import { insertId, transaction, type Database } from "./db.ts";
import { NotFoundError, ValidationError } from "./errors.ts";
import { moveStock } from "./inventory.ts";
import { percentOf } from "./money.ts";
import { loadOrder, orderFor } from "./orders.ts";
import { gateway as defaultGateway, type PaymentGateway } from "./payments.ts";
import type { Order, ReturnRequest, User } from "./types.ts";

export interface ReturnPolicy {
  version: number;
  windowDays: number;
  restockingFeePercent: number;
  summary: string;
}

export function policyFor(db: Database, version: number): ReturnPolicy {
  const row = db
    .prepare(
      `
        SELECT version,
          window_days AS windowDays,
          restocking_fee_percent AS restockingFeePercent,
          summary
        FROM return_policies
        WHERE version = ?
      `,
    )
    .get(version) as ReturnPolicy | undefined;
  if (!row) throw new NotFoundError("Return policy not found.");
  return { ...row };
}

// Pro rata to the order's discounts, minus the policy fee, never above what is left to refund.
export function refundAmount(
  order: Order,
  policy: ReturnPolicy,
  lines: { orderLineId: number; quantity: number }[],
): number {
  const gross = lines.reduce(
    (sum, item) =>
      sum +
      order.lines.find((line) => line.id === item.orderLineId)!.unitPriceCents *
        item.quantity,
    0,
  );
  const paid = Math.round(
    (gross * (order.subtotalCents - order.discountCents)) / order.subtotalCents,
  );
  return Math.max(
    0,
    Math.min(
      paid - percentOf(paid, policy.restockingFeePercent),
      order.totalCents - order.refundedCents,
    ),
  );
}

export function requestReturn(
  db: Database,
  user: User,
  orderId: number,
  quantities: Map<number, number>,
  at: Date = new Date(),
): ReturnRequest {
  const order = orderFor(db, user, orderId);
  if (order.status !== "delivered" || !order.deliveredAt)
    throw new ValidationError("Returns open once the order is delivered.");
  const policy = policyFor(db, order.policyVersion);
  const deadline = new Date(
    new Date(order.deliveredAt).getTime() + policy.windowDays * 86_400_000,
  );
  if (at > deadline)
    throw new ValidationError(
      `The ${policy.windowDays}-day return window closed on ` +
        `${deadline.toISOString().slice(0, 10)}.`,
    );
  const pending = db
    .prepare(
      `
        SELECT rl.order_line_id AS id,
          SUM(rl.quantity) AS q
        FROM return_lines rl
        JOIN returns r
        ON r.id = rl.return_id
        WHERE r.order_id = ? AND r.status = 'requested'
        GROUP BY rl.order_line_id
      `,
    )
    .all(orderId) as { id: number; q: number }[];
  const lines = [...quantities]
    .filter(([, quantity]) => quantity > 0)
    .map(([orderLineId, quantity]) => ({ orderLineId, quantity }));
  if (!lines.length)
    throw new ValidationError("Choose at least one item to return.");
  for (const item of lines) {
    const line = order.lines.find(
      (candidate) => candidate.id === item.orderLineId,
    );
    if (!line)
      throw new ValidationError("That item is not part of this order.");
    const open = pending.find((row) => row.id === line.id)?.q ?? 0;
    if (
      !Number.isInteger(item.quantity) ||
      item.quantity > line.quantity - line.returnedQuantity - open
    ) {
      throw new ValidationError(
        `You can return at most ${line.quantity - line.returnedQuantity - open} of ${line.name}.`,
      );
    }
  }
  const refundCents = refundAmount(order, policy, lines);
  const id = transaction(db, () => {
    const returnId = insertId(
      db
        .prepare(
          `
            INSERT INTO returns (order_id, status, refund_cents, created_at)
            VALUES (?,
          ` + "'requested', ?, ?)",
        )
        .run(orderId, refundCents, at.toISOString()),
    );
    for (const item of lines)
      db.prepare(
        `
          INSERT INTO return_lines (return_id, order_line_id, quantity)
          VALUES (?, ?, ?)
        `,
      ).run(returnId, item.orderLineId, item.quantity);
    return returnId;
  });
  return loadReturn(db, id);
}

export function loadReturn(db: Database, returnId: number): ReturnRequest {
  const row = db
    .prepare(
      `
        SELECT id,
          order_id AS orderId,
          status,
          refund_cents AS refundCents,
          created_at AS
      ` + "createdAt FROM returns WHERE id = ?",
    )
    .get(returnId) as Omit<ReturnRequest, "lines"> | undefined;
  if (!row) throw new NotFoundError("Return not found.");
  const lines = db
    .prepare(
      `
        SELECT order_line_id AS orderLineId,
          quantity
        FROM return_lines
        WHERE return_id = ?
      `,
    )
    .all(returnId)
    .map((row) => ({ ...row })) as never;
  return { ...row, lines };
}

export function listReturns(
  db: Database,
  orderId: number | null = null,
): ReturnRequest[] {
  const rows = db
    .prepare(
      `
        SELECT id
        FROM returns
        WHERE ? IS NULL OR order_id = ?
        ORDER BY id DESC
      `,
    )
    .all(orderId, orderId) as { id: number }[];
  return rows.map(({ id }) => loadReturn(db, id));
}

// Approval restocks, marks lines returned and refunds; rejection only closes the request.
export function decideReturn(
  db: Database,
  returnId: number,
  approve: boolean,
  gateway: PaymentGateway = defaultGateway,
): ReturnRequest {
  const request = loadReturn(db, returnId);
  if (request.status !== "requested")
    throw new ValidationError("This return was already decided.");
  transaction(db, () => {
    db.prepare("UPDATE returns SET status = ? WHERE id = ?").run(
      approve ? "approved" : "rejected",
      returnId,
    );
    if (!approve) return;
    const order = loadOrder(db, request.orderId);
    for (const item of request.lines) {
      const line = order.lines.find(
        (candidate) => candidate.id === item.orderLineId,
      )!;
      db.prepare(
        `
          UPDATE order_lines
          SET returned_quantity = returned_quantity + ?
          WHERE id = ?
        `,
      ).run(item.quantity, line.id);
      moveStock(
        db,
        line.productId,
        item.quantity,
        "return",
        `return ${returnId}`,
      );
    }
    const refund = Math.min(
      request.refundCents,
      order.totalCents - order.refundedCents,
    );
    db.prepare(
      "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?",
    ).run(refund, order.id);
    gateway.refund(order.paymentRef, refund);
  });
  return loadReturn(db, returnId);
}
