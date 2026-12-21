import type { Db } from "./db.ts";
import { isoNow, transaction } from "./db.ts";
import type { User } from "./accounts.ts";
import { formatAddress, listAddresses } from "./accounts.ts";
import { activePolicy } from "./admin.ts";
import type { ReturnPolicy } from "./admin.ts";
import { cartFor, cartLines, emptyCart } from "./cart.ts";
import { validateReturn } from "../../shared/validation.ts";
import {
  ForbiddenError,
  NotFoundError,
  rejectInvalid,
  StoreError,
} from "./errors.ts";
import { adjustStock } from "./inventory.ts";
import { sendEmail } from "./mail.ts";
import { formatCents } from "./money.ts";
import { chargeCard } from "./payments.ts";
import { quote } from "./pricing.ts";

export type OrderStatus =
  "pending" | "packed" | "in_transit" | "delivered" | "cancelled";

export const SHIPMENT_FLOW: Record<OrderStatus, OrderStatus[]> = {
  pending: ["packed", "cancelled"],
  packed: ["in_transit", "cancelled"],
  in_transit: ["delivered"],
  delivered: [],
  cancelled: [],
};

const DAY_MS = 86_400_000;

export interface OrderLine {
  id: number;
  product_id: number;
  name: string;
  quantity: number;
  unit_price_cents: number;
  paid_cents: number;
  returned: number;
}

export interface Order {
  id: number;
  user_id: number;
  email: string;
  status: OrderStatus;
  address: string;
  subtotal_cents: number;
  discount_cents: number;
  shipping_cents: number;
  total_cents: number;
  refunded_cents: number;
  coupon_code: string | null;
  tracking_number: string | null;
  created_at: string;
  delivered_at: string | null;
  policy: ReturnPolicy;
  lines: OrderLine[];
  returns: {
    id: number;
    line_id: number;
    quantity: number;
    status: string;
    refund_cents: number;
    reason: string;
  }[];
  events: { status: string; note: string; created_at: string }[];
  payments: { kind: string; amount_cents: number; reference: string }[];
  return_open_until: string | null;
}

export interface CheckoutInput {
  idempotencyKey?: string;
  card?: string;
  coupon?: string;
  addressId?: number;
}

export function getOrder(db: Db, orderId: number): Order {
  const order = db
    .prepare(
      "SELECT o.*, u.email FROM orders o JOIN users u ON u.id = o.user_id WHERE o.id = ?",
    )
    .get(orderId) as (Order & { policy_id: number }) | undefined;
  if (!order) throw new NotFoundError("Order");
  const policy = db
    .prepare("SELECT * FROM return_policies WHERE id = ?")
    .get(order.policy_id) as unknown as ReturnPolicy;
  const lines = db
    .prepare(
      `SELECT l.*, COALESCE((SELECT SUM(quantity)
        FROM returns r
        WHERE r.line_id = l.id AND r.status != 'rejected'), 0) AS returned
    FROM order_lines l WHERE l.order_id = ? ORDER BY l.id`,
    )
    .all(orderId) as unknown as OrderLine[];
  return {
    ...order,
    policy,
    lines,
    returns: db
      .prepare(
        `SELECT id, line_id, quantity, status, refund_cents, reason
          FROM returns
          WHERE order_id = ?
          ORDER BY id`,
      )
      .all(orderId) as never,
    events: db
      .prepare(
        "SELECT status, note, created_at FROM tracking_events WHERE order_id = ? ORDER BY id",
      )
      .all(orderId) as never,
    payments: db
      .prepare(
        "SELECT kind, amount_cents, reference FROM payments WHERE order_id = ? ORDER BY id",
      )
      .all(orderId) as never,
    return_open_until: order.delivered_at
      ? new Date(
          Date.parse(order.delivered_at) + policy.window_days * DAY_MS,
        ).toISOString()
      : null,
  };
}

export function orderForViewer(db: Db, user: User, orderId: number): Order {
  const order = getOrder(db, orderId);
  if (user.role === "customer" && order.user_id !== user.id)
    throw new ForbiddenError();
  return order;
}

export function listOrders(
  db: Db,
  userId: number,
): Pick<Order, "id" | "status" | "total_cents" | "created_at">[] {
  return db
    .prepare(
      "SELECT id, status, total_cents, created_at FROM orders WHERE user_id = ? ORDER BY id DESC",
    )
    .all(userId) as never;
}

export function listAdminOrders(
  db: Db,
  filters: { q?: string; status?: string } = {},
): Pick<Order, "id" | "status" | "total_cents" | "created_at" | "email">[] {
  const status = String(filters.status ?? "");
  const q = `%${String(filters.q ?? "")
    .trim()
    .toLowerCase()}%`;
  return db
    .prepare(
      `SELECT o.id, o.status, o.total_cents, o.created_at, u.email
        FROM orders o
        JOIN users u ON u.id = o.user_id
    WHERE
        (? = '' OR o.status = ?) AND (lower(u.email) LIKE ? OR CAST(o.id AS
        TEXT) LIKE ?)
      ORDER BY o.id DESC`,
    )
    .all(status, status, q, q) as never;
}

function addEvent(
  db: Db,
  orderId: number,
  status: string,
  note: string,
  now: Date,
): void {
  db.prepare(
    "INSERT INTO tracking_events (order_id, status, note, created_at) VALUES (?, ?, ?, ?)",
  ).run(orderId, status, note, isoNow(now));
}

export function checkout(
  db: Db,
  user: User,
  input: CheckoutInput,
  now = new Date(),
): Order {
  const key = String(input.idempotencyKey ?? "").trim();
  if (!key)
    throw new StoreError("Missing checkout key; reload the checkout page");
  const result = transaction(db, (): { id: number; created: boolean } => {
    // A retried form returns the order it already created, without a second charge.
    const existing = db
      .prepare(
        "SELECT id FROM orders WHERE user_id = ? AND idempotency_key = ?",
      )
      .get(user.id, key) as { id: number } | undefined;
    if (existing) return { id: existing.id, created: false };
    const cartId = cartFor(db, { userId: user.id });
    const lines = cartLines(db, cartId);
    if (!lines.length) throw new StoreError("Your cart is empty");
    const addresses = listAddresses(db, user.id);
    const address = input.addressId
      ? addresses.find((item) => item.id === Number(input.addressId))
      : addresses.find((item) => item.is_default);
    if (!address)
      throw new StoreError("Add a shipping address before checkout");
    const totals = quote(db, user, lines, input.coupon ?? "", now);
    const policy = activePolicy(db);
    const id = Number(
      db
        .prepare(
          `INSERT
              INTO orders (user_id, idempotency_key, status, address,
              subtotal_cents, discount_cents, shipping_cents,
        total_cents, coupon_code, policy_id, created_at)
          VALUES (?, ?, 'pending', ?, ?, ?, ?, ?, ?, ?, ?)`,
        )
        .run(
          user.id,
          key,
          formatAddress(address),
          totals.subtotal_cents,
          totals.member_discount_cents + totals.coupon_discount_cents,
          totals.shipping_cents,
          totals.total_cents,
          totals.coupon_code,
          policy.id,
          isoNow(now),
        ).lastInsertRowid,
    );
    // cartLines is ordered by product id, so stock rows are always reserved in the same order.
    lines.forEach((line, index) => {
      if (line.members_only && !user.plan_code)
        throw new ForbiddenError(`${line.name} is for members only`);
      adjustStock(db, line.product_id, -line.quantity, "sale", id, now);
      db.prepare(
        `INSERT
            INTO order_lines (order_id, product_id, name, quantity,
            unit_price_cents, paid_cents)
          VALUES (?, ?, ?, ?, ?, ?)`,
      ).run(
        id,
        line.product_id,
        line.name,
        line.quantity,
        line.unit_price_cents,
        totals.line_paid_cents[index],
      );
    });
    if (totals.coupon_code) {
      db.prepare(
        "INSERT INTO coupon_redemptions (coupon_code, user_id, order_id) VALUES (?, ?, ?)",
      ).run(totals.coupon_code, user.id, id);
    }
    addEvent(db, id, "pending", "Order placed", now);
    emptyCart(db, cartId as number);
    // Charge last: a decline throws and rolls back the order, the reservation and the coupon use.
    const reference = chargeCard(
      String(input.card ?? ""),
      totals.total_cents,
      `CHG-${id}`,
    );
    db.prepare(
      `INSERT INTO payments (order_id, kind, amount_cents, reference, created_at)
        VALUES (?, 'charge', ?, ?, ?)`,
    ).run(id, totals.total_cents, reference, isoNow(now));
    return { id, created: true };
  });
  if (result.created) {
    const order = getOrder(db, result.id);
    sendEmail(
      db,
      user.email,
      `Order #${order.id} confirmed`,
      `We received your order of ${formatCents(order.total_cents)}.`,
      now,
    );
    return order;
  }
  return getOrder(db, result.id);
}

function refund(
  db: Db,
  orderId: number,
  amount: number,
  reference: string,
  now: Date,
): number {
  const order = db
    .prepare("SELECT total_cents, refunded_cents FROM orders WHERE id = ?")
    .get(orderId) as { total_cents: number; refunded_cents: number };
  const capped = Math.min(amount, order.total_cents - order.refunded_cents);
  db.prepare(
    "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?",
  ).run(capped, orderId);
  db.prepare(
    `INSERT INTO payments (order_id, kind, amount_cents, reference, created_at)
      VALUES (?, 'refund', ?, ?, ?)`,
  ).run(orderId, capped, reference, isoNow(now));
  return capped;
}

export function cancelOrder(
  db: Db,
  user: User,
  orderId: number,
  now = new Date(),
): Order {
  transaction(db, () => {
    const order =
      user.role === "customer"
        ? orderForViewer(db, user, orderId)
        : getOrder(db, orderId);
    if (!SHIPMENT_FLOW[order.status].includes("cancelled"))
      throw new StoreError("Orders can only be cancelled before dispatch", 409);
    for (const line of order.lines)
      adjustStock(
        db,
        line.product_id,
        line.quantity,
        "cancellation",
        order.id,
        now,
      );
    db.prepare("UPDATE orders SET status = 'cancelled' WHERE id = ?").run(
      order.id,
    );
    refund(
      db,
      order.id,
      order.total_cents - order.refunded_cents,
      `REF-${order.id}-cancel`,
      now,
    );
    addEvent(db, order.id, "cancelled", `Cancelled by ${user.role}`, now);
  });
  return getOrder(db, orderId);
}

export function advanceShipment(
  db: Db,
  user: User,
  orderId: number,
  next: OrderStatus,
  now = new Date(),
): Order {
  if (user.role === "customer")
    throw new ForbiddenError("Only staff can move shipments");
  const order = getOrder(db, orderId);
  if (!SHIPMENT_FLOW[order.status]?.includes(next))
    throw new StoreError(
      `Cannot move an order from ${order.status} to ${next}`,
      409,
    );
  if (next === "cancelled") return cancelOrder(db, user, orderId, now);
  transaction(db, () => {
    const tracking =
      next === "in_transit"
        ? `TRK-${String(order.id).padStart(6, "0")}`
        : order.tracking_number;
    db.prepare(
      "UPDATE orders SET status = ?, tracking_number = ?, delivered_at = ? WHERE id = ?",
    ).run(
      next,
      tracking,
      next === "delivered" ? isoNow(now) : order.delivered_at,
      order.id,
    );
    addEvent(
      db,
      order.id,
      next,
      next === "in_transit"
        ? `Handed to carrier, tracking ${tracking}`
        : `Marked ${next.replace("_", " ")}`,
      now,
    );
  });
  return getOrder(db, orderId);
}

// Pro rata to what the line actually paid after discounts, minus the policy's restocking fee.
export function refundFor(
  line: Pick<OrderLine, "paid_cents" | "quantity">,
  quantity: number,
  feePercent = 0,
): number {
  const gross = Math.floor((line.paid_cents * quantity) / line.quantity);
  return gross - Math.round((gross * feePercent) / 100);
}

export function requestReturn(
  db: Db,
  user: User,
  orderId: number,
  items: unknown,
  reason: unknown,
  now = new Date(),
): Order {
  transaction(db, () => {
    const order = orderForViewer(db, user, orderId);
    if (order.user_id !== user.id)
      throw new ForbiddenError("Only the customer can request a return");
    if (order.status !== "delivered")
      throw new StoreError("Returns open only after delivery", 409);
    if (isoNow(now) > (order.return_open_until as string))
      throw new StoreError("The return window for this order has closed", 409);
    rejectInvalid(validateReturn({ items, reason }, order.lines));
    const wanted = (items as { lineId: unknown; quantity: unknown }[]).filter(
      (item) => Number(item.quantity) > 0,
    );
    for (const item of wanted) {
      const line = order.lines.find(
        (candidate) => candidate.id === Number(item.lineId),
      ) as OrderLine;
      const quantity = Number(item.quantity);
      db.prepare(
        `INSERT
            INTO returns (order_id, line_id, quantity, refund_cents, reason,
            created_at)
          VALUES (?, ?, ?, ?, ?, ?)`,
      ).run(
        order.id,
        line.id,
        quantity,
        refundFor(line, quantity, order.policy.restocking_fee_percent),
        String(reason).trim(),
        isoNow(now),
      );
    }
  });
  return getOrder(db, orderId);
}

export function listPendingReturns(db: Db): {
  id: number;
  order_id: number;
  name: string;
  quantity: number;
  refund_cents: number;
  reason: string;
}[] {
  return db
    .prepare(
      `SELECT r.id, r.order_id, l.name, r.quantity, r.refund_cents, r.reason FROM returns r
    JOIN order_lines l ON l.id = r.line_id WHERE r.status = 'requested' ORDER BY r.id`,
    )
    .all() as never;
}

export function decideReturn(
  db: Db,
  user: User,
  returnId: number,
  approve: boolean,
  now = new Date(),
): Order {
  if (user.role !== "manager")
    throw new ForbiddenError("Only managers decide returns");
  const row = db
    .prepare(
      `SELECT r.*, l.product_id
        FROM returns r
        JOIN order_lines l ON l.id = r.line_id
        WHERE r.id = ?`,
    )
    .get(returnId) as
    | {
        order_id: number;
        product_id: number;
        quantity: number;
        status: string;
        refund_cents: number;
      }
    | undefined;
  if (!row) throw new NotFoundError("Return");
  if (row.status !== "requested")
    throw new StoreError("This return was already decided", 409);
  transaction(db, () => {
    db.prepare("UPDATE returns SET status = ? WHERE id = ?").run(
      approve ? "approved" : "rejected",
      returnId,
    );
    if (approve) {
      adjustStock(
        db,
        row.product_id,
        row.quantity,
        "return",
        row.order_id,
        now,
      );
      refund(
        db,
        row.order_id,
        row.refund_cents,
        `REF-${row.order_id}-R${returnId}`,
        now,
      );
    }
  });
  return getOrder(db, row.order_id);
}
