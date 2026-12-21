import { transaction, type Database } from "./db.ts";
import { NotFoundError, ValidationError } from "./errors.ts";
import { moveStock } from "./inventory.ts";
import { gateway as defaultGateway, type PaymentGateway } from "./payments.ts";
import { assertOrderAccess } from "./permissions.ts";
import { ShipmentFlow } from "./shipping.ts";
import type {
  Order,
  OrderLine,
  ShipmentEvent,
  ShipmentStatus,
  User,
} from "./types.ts";

const ORDER_COLUMNS = `
  id,
  user_id AS userId,
  status,
  address,
  subtotal_cents AS subtotalCents,
  discount_cents AS discountCents,
  shipping_cents AS shippingCents,
  total_cents AS totalCents,
  refunded_cents AS refundedCents,
  coupon_code AS couponCode,
  policy_version AS policyVersion,
  tracking_number AS trackingNumber,
  payment_ref AS paymentRef,
  created_at AS createdAt,
  delivered_at AS deliveredAt
`;

export function loadOrder(db: Database, orderId: number): Order {
  const row = db
    .prepare(
      `
        SELECT ${ORDER_COLUMNS}
        FROM orders
        WHERE id = ?
      `,
    )
    .get(orderId) as Omit<Order, "lines" | "events"> | undefined;
  if (!row) throw new NotFoundError("Order not found.");
  const lines = db
    .prepare(
      `
        SELECT id,
          product_id AS productId,
          name,
          unit_price_cents AS unitPriceCents,
          quantity,
          returned_quantity AS returnedQuantity
        FROM order_lines
        WHERE order_id = ?
        ORDER BY id
      `,
    )
    .all(orderId) as unknown as OrderLine[];
  const events = db
    .prepare(
      `
        SELECT status,
          note,
          created_at AS createdAt
        FROM shipment_events
        WHERE order_id = ?
      ` + "ORDER BY id",
    )
    .all(orderId) as unknown as ShipmentEvent[];
  return {
    ...row,
    lines: lines.map((line) => ({ ...line })),
    events: events.map((event) => ({ ...event })),
  };
}

export function orderFor(db: Database, user: User, orderId: number): Order {
  const order = loadOrder(db, orderId);
  assertOrderAccess(user, order);
  return order;
}

export function listOrders(db: Database, userId: number): Order[] {
  const ids = db
    .prepare("SELECT id FROM orders WHERE user_id = ? ORDER BY id DESC")
    .all(userId) as { id: number }[];
  return ids.map(({ id }) => loadOrder(db, id));
}

export function searchOrders(
  db: Database,
  status: ShipmentStatus | "" = "",
  email: string = "",
): (Order & { email: string })[] {
  const rows = db
    .prepare(
      `
        SELECT o.id,
          u.email
        FROM orders o
        JOIN users u ON u.id = o.user_id
        WHERE (? = '' OR o.status = ?) AND u.email LIKE ?
        ORDER BY o.id DESC
      `,
    )
    .all(status, status, `%${email}%`) as { id: number; email: string }[];
  return rows.map((row) => ({ ...loadOrder(db, row.id), email: row.email }));
}

export function cancelOrder(
  db: Database,
  user: User,
  orderId: number,
  gateway: PaymentGateway = defaultGateway,
): Order {
  const order = orderFor(db, user, orderId);
  if (order.status !== "pending" && order.status !== "packed")
    throw new ValidationError("Orders can only be cancelled before dispatch.");
  transaction(db, () => {
    new ShipmentFlow(db).move(
      order.id,
      "cancelled",
      `Cancelled by ${user.email}`,
    );
    for (const line of order.lines)
      moveStock(
        db,
        line.productId,
        line.quantity,
        "cancellation",
        `order ${order.id}`,
      );
    const refund = order.totalCents - order.refundedCents;
    db.prepare(
      "UPDATE orders SET refunded_cents = total_cents WHERE id = ?",
    ).run(order.id);
    gateway.refund(order.paymentRef, refund);
  });
  return loadOrder(db, order.id);
}

export function advanceShipment(
  db: Database,
  orderId: number,
  to: ShipmentStatus,
  actor: User,
): Order {
  if (to === "cancelled")
    throw new ValidationError("Use order cancellation to cancel an order.");
  transaction(db, () =>
    new ShipmentFlow(db).move(orderId, to, `Updated by ${actor.email}`),
  );
  return loadOrder(db, orderId);
}
