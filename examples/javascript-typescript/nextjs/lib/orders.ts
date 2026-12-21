import { all, one, run, transaction, type Db } from "./db.ts";
import { isMember, userById } from "./auth.ts";
import { cartForUser, cartLines, emptyCart } from "./cart.ts";
import { CouponError, TransitionError, ValidationError } from "./errors.ts";
import { moveStock } from "./inventory.ts";
import { sendMail } from "./mail.ts";
import { formatPrice } from "./money.ts";
import { charge, normalizeCard, refund } from "./payments.ts";
import {
  allocatePaid,
  CouponRule,
  quote,
  returnRefund,
  type CouponRow,
  type Plan,
} from "./pricing.ts";
import { formatAddress, type Address } from "./account.ts";

export type OrderStatus =
  "pending" | "packed" | "in_transit" | "delivered" | "cancelled";
export const TRANSITIONS: Record<OrderStatus, OrderStatus[]> = {
  pending: ["packed", "cancelled"],
  packed: ["in_transit", "cancelled"],
  in_transit: ["delivered"],
  delivered: [],
  cancelled: [],
};
export const STATUS_LABELS: Record<OrderStatus, string> = {
  pending: "Pending",
  packed: "Packed",
  in_transit: "In transit",
  delivered: "Delivered",
  cancelled: "Cancelled",
};

export interface Order {
  id: number;
  number: string;
  user_id: number;
  status: OrderStatus;
  address: string;
  subtotal_cents: number;
  discount_cents: number;
  shipping_cents: number;
  total_cents: number;
  refunded_cents: number;
  coupon_id: number | null;
  policy_id: number;
  tracking_number: string | null;
  delivered_at: string | null;
  created_at: string;
  email?: string;
}
export interface OrderLine {
  id: number;
  product_id: number;
  name: string;
  unit_price_cents: number;
  quantity: number;
  paid_cents: number;
  returnable: number;
}
export interface TrackingEvent {
  status: string;
  note: string;
  created_at: string;
}
export interface ReturnRequest {
  id: number;
  order_id: number;
  status: "requested" | "approved" | "rejected";
  refund_cents: number;
  created_at: string;
  items: string;
}
export interface Policy {
  id: number;
  version: number;
  window_days: number;
  restocking_fee_percent: number;
  active: number;
}
export interface OrderDetail extends Order {
  lines: OrderLine[];
  events: TrackingEvent[];
  returns: ReturnRequest[];
  policy: Policy;
}
export interface CheckoutInput {
  userId: number;
  addressId: number;
  cardNumber: string;
  idempotencyKey: string;
  couponCode?: string;
  now?: Date;
}

function event(
  db: Db,
  orderId: number,
  status: string,
  note: string,
  now: Date,
): void {
  run(
    db,
    "INSERT INTO tracking_events (order_id, status, note, created_at) VALUES (?, ?, ?, ?)",
    orderId,
    status,
    note,
    now.toISOString(),
  );
}

export function checkout(
  db: Db,
  input: CheckoutInput,
): { orderId: number; replay: boolean } {
  const now = input.now ?? new Date();
  const key = input.idempotencyKey.trim();
  if (!key)
    throw new ValidationError(
      "The checkout form expired. Reload the cart and try again.",
    );
  const card = normalizeCard(input.cardNumber);
  const result = transaction(db, () => {
    const prior = one<{ id: number; user_id: number }>(
      db,
      "SELECT id, user_id FROM orders WHERE idempotency_key = ?",
      key,
    );
    if (prior) {
      if (prior.user_id !== input.userId)
        throw new ValidationError(
          "The checkout form expired. Reload the cart and try again.",
        );
      return { orderId: prior.id, replay: true };
    }
    const user = userById(db, input.userId)!;
    const address = one<Address>(
      db,
      "SELECT * FROM addresses WHERE id = ? AND user_id = ?",
      input.addressId,
      user.id,
    );
    if (!address) throw new ValidationError("Choose a delivery address.");
    const cartId = cartForUser(db, user.id);
    // ordered by product id, so stock rows are always taken in the same order
    const lines = cartLines(db, cartId);
    if (lines.length === 0) throw new ValidationError("Your cart is empty.");
    const member = isMember(user, now);
    const restricted = lines.find((line) => line.members_only && !member);
    if (restricted)
      throw new ValidationError(`${restricted.name} is for members only.`);
    const subtotal = lines.reduce(
      (sum, line) => sum + line.price_cents * line.quantity,
      0,
    );
    const plan = member
      ? (one<Plan>(db, "SELECT * FROM plans WHERE id = ?", user.plan_id) ??
        null)
      : null;
    let rule: CouponRule | null = null;
    const code = input.couponCode?.trim().toUpperCase();
    if (code) {
      const coupon = one<CouponRow>(
        db,
        "SELECT * FROM coupons WHERE code = ?",
        code,
      );
      if (!coupon) throw new CouponError(`Coupon ${code} does not exist.`);
      rule = new CouponRule(coupon);
      rule.assertValid(subtotal, {
        isMember: member,
        now,
        usedByCustomer: Boolean(
          one(
            db,
            "SELECT 1 FROM coupon_redemptions WHERE coupon_id = ? AND user_id = ?",
            coupon.id,
            user.id,
          ),
        ),
        totalUses: one<{ n: number }>(
          db,
          "SELECT COUNT(*) AS n FROM coupon_redemptions WHERE coupon_id = ?",
          coupon.id,
        )!.n,
      });
    }
    const price = quote(subtotal, plan, rule);
    const policy = one<Policy>(
      db,
      "SELECT * FROM return_policies WHERE active = 1",
    );
    if (!policy)
      throw new ValidationError("The shop has no active return policy yet.");
    const orderId = run(
      db,
      `INSERT
          INTO orders (user_id, status, address, subtotal_cents, discount_cents,
          shipping_cents, total_cents,
        coupon_id, policy_id, idempotency_key, created_at)
          VALUES (?, 'pending', ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      user.id,
      formatAddress(address),
      subtotal,
      price.memberDiscount + price.couponDiscount,
      price.shipping,
      price.total,
      rule?.coupon.id ?? null,
      policy.id,
      key,
      now.toISOString(),
    ).id;
    const number = `NX-${String(orderId).padStart(5, "0")}`;
    run(db, "UPDATE orders SET number = ? WHERE id = ?", number, orderId);
    const paid = allocatePaid(
      lines.map((line) => line.price_cents * line.quantity),
      price.total - price.shipping,
    );
    lines.forEach((line, index) => {
      moveStock(db, line.product_id, -line.quantity, "sale", number);
      run(
        db,
        `INSERT
            INTO order_lines (order_id, product_id, name, unit_price_cents,
            quantity, paid_cents)
          VALUES (?, ?, ?, ?, ?, ?)`,
        orderId,
        line.product_id,
        line.name,
        line.price_cents,
        line.quantity,
        paid[index],
      );
    });
    if (rule)
      run(
        db,
        "INSERT INTO coupon_redemptions (coupon_id, user_id, order_id) VALUES (?, ?, ?)",
        rule.coupon.id,
        user.id,
        orderId,
      );
    event(db, orderId, "pending", "Order placed", now);
    emptyCart(db, cartId);
    // last: a decline rolls everything back
    charge(db, user.id, price.total, card, `Order ${number}`, orderId);
    return { orderId, replay: false };
  });
  if (!result.replay) {
    const order = getOrder(db, result.orderId)!;
    sendMail(
      db,
      userById(db, input.userId)!.email,
      `Order ${order.number} confirmed`,
      `Thank you. Total paid: ${formatPrice(order.total_cents)}. Track it under My orders.`,
    );
  }
  return result;
}

export function listOrders(
  db: Db,
  filter: { userId?: number; status?: string; q?: string } = {},
): Order[] {
  const where: string[] = [];
  const params: (string | number)[] = [];
  if (filter.userId !== undefined) {
    where.push("o.user_id = ?");
    params.push(filter.userId);
  }
  if (filter.status) {
    where.push("o.status = ?");
    params.push(filter.status);
  }
  if (filter.q?.trim()) {
    where.push("(o.number LIKE ? OR u.email LIKE ?)");
    params.push(`%${filter.q.trim()}%`, `%${filter.q.trim()}%`);
  }
  return all<Order>(
    db,
    `SELECT o.*, u.email FROM orders o JOIN users u ON u.id = o.user_id
    ${where.length ? `WHERE ${where.join(" AND ")}` : ""} ORDER BY o.id DESC`,
    ...params,
  );
}

export function getOrder(db: Db, orderId: number): OrderDetail | undefined {
  const order = one<Order>(
    db,
    "SELECT o.*, u.email FROM orders o JOIN users u ON u.id = o.user_id WHERE o.id = ?",
    orderId,
  );
  if (!order) return undefined;
  return {
    ...order,
    lines: all<OrderLine>(
      db,
      `SELECT l.*, l.quantity - COALESCE((SELECT SUM(rl.quantity) FROM return_lines rl
        JOIN return_requests r ON r.id = rl.return_id
          WHERE rl.order_line_id = l.id AND r.status != 'rejected'), 0) AS returnable
      FROM order_lines l WHERE l.order_id = ? ORDER BY l.id`,
      orderId,
    ),
    events: all<TrackingEvent>(
      db,
      "SELECT status, note, created_at FROM tracking_events WHERE order_id = ? ORDER BY id",
      orderId,
    ),
    returns: listReturns(db, orderId),
    policy: one<Policy>(
      db,
      "SELECT * FROM return_policies WHERE id = ?",
      order.policy_id,
    )!,
  };
}

export function listReturns(
  db: Db,
  orderId: number | null = null,
): ReturnRequest[] {
  return all<ReturnRequest>(
    db,
    `SELECT r.*, (SELECT GROUP_CONCAT(rl.quantity || ' × ' || l.name, ', ') FROM return_lines rl
      JOIN order_lines l ON l.id = rl.order_line_id WHERE rl.return_id = r.id) AS items
    FROM return_requests r WHERE ? IS NULL OR r.order_id = ? ORDER BY r.id DESC`,
    orderId,
    orderId,
  );
}

export function cancelOrder(
  db: Db,
  orderId: number,
  now: Date = new Date(),
): void {
  transaction(db, () => {
    const order = getOrder(db, orderId);
    if (!order) throw new ValidationError("Order not found.");
    if (!TRANSITIONS[order.status].includes("cancelled"))
      throw new TransitionError(
        "Only orders that have not been dispatched can be cancelled.",
      );
    for (const line of [...order.lines].sort(
      (a, b) => a.product_id - b.product_id,
    )) {
      moveStock(
        db,
        line.product_id,
        line.quantity,
        "cancellation",
        order.number,
      );
    }
    refund(
      db,
      order.user_id,
      order.id,
      order.total_cents - order.refunded_cents,
      `Cancellation of ${order.number}`,
    );
    run(
      db,
      "UPDATE orders SET status = 'cancelled', refunded_cents = total_cents WHERE id = ?",
      order.id,
    );
    event(db, order.id, "cancelled", "Order cancelled and fully refunded", now);
  });
}

export function advanceShipment(
  db: Db,
  orderId: number,
  to: OrderStatus,
  now: Date = new Date(),
): void {
  if (to === "cancelled") return cancelOrder(db, orderId, now);
  transaction(db, () => {
    const order = one<Order>(db, "SELECT * FROM orders WHERE id = ?", orderId);
    if (!order) throw new ValidationError("Order not found.");
    if (!TRANSITIONS[order.status].includes(to)) {
      throw new TransitionError(
        `An order cannot move from ${STATUS_LABELS[order.status]} to ${STATUS_LABELS[to] ?? to}.`,
      );
    }
    const tracking =
      to === "in_transit"
        ? `TRK${String(order.id).padStart(9, "0")}`
        : order.tracking_number;
    run(
      db,
      "UPDATE orders SET status = ?, tracking_number = ?, delivered_at = ? WHERE id = ?",
      to,
      tracking,
      to === "delivered" ? now.toISOString() : order.delivered_at,
      order.id,
    );
    event(
      db,
      order.id,
      to,
      to === "in_transit"
        ? `Handed to the carrier, tracking ${tracking}`
        : STATUS_LABELS[to],
      now,
    );
  });
}

export function returnDeadline(
  order: Pick<OrderDetail, "delivered_at" | "policy">,
): Date | null {
  return order.delivered_at
    ? new Date(
        new Date(order.delivered_at).getTime() +
          order.policy.window_days * 86_400_000,
      )
    : null;
}

export function requestReturn(
  db: Db,
  orderId: number,
  quantities: Map<number, number>,
  now: Date = new Date(),
): number {
  return transaction(db, () => {
    const order = getOrder(db, orderId);
    if (!order) throw new ValidationError("Order not found.");
    if (order.status !== "delivered")
      throw new TransitionError("Returns open only after delivery.");
    const deadline = returnDeadline(order)!;
    if (now > deadline)
      throw new TransitionError(
        `The ${order.policy.window_days}-day return window ` +
          `of policy v${order.policy.version} has closed.`,
      );
    const parts = order.lines
      .filter((line) => (quantities.get(line.id) ?? 0) > 0)
      .map((line) => {
        const returnQuantity = quantities.get(line.id)!;
        if (
          !Number.isInteger(returnQuantity) ||
          returnQuantity > line.returnable
        ) {
          throw new ValidationError(
            `You can return at most ${line.returnable} × ${line.name}.`,
          );
        }
        return {
          line,
          paid: line.paid_cents,
          quantity: line.quantity,
          returnQuantity,
        };
      });
    if (parts.length === 0)
      throw new ValidationError("Choose at least one item to return.");
    const committed =
      order.refunded_cents +
      order.returns
        .filter((r) => r.status === "requested")
        .reduce((sum, r) => sum + r.refund_cents, 0);
    const amount = returnRefund(
      parts,
      order.policy.restocking_fee_percent,
      order.total_cents - committed,
    );
    const returnId = run(
      db,
      `INSERT INTO return_requests (order_id, status, refund_cents, created_at)
        VALUES (?, 'requested', ?, ?)`,
      orderId,
      amount,
      now.toISOString(),
    ).id;
    for (const part of parts)
      run(
        db,
        "INSERT INTO return_lines (return_id, order_line_id, quantity) VALUES (?, ?, ?)",
        returnId,
        part.line.id,
        part.returnQuantity,
      );
    event(
      db,
      orderId,
      "return_requested",
      `Return requested, refund ${formatPrice(amount)} on approval`,
      now,
    );
    return returnId;
  });
}

export function decideReturn(
  db: Db,
  returnId: number,
  approve: boolean,
  now: Date = new Date(),
): void {
  transaction(db, () => {
    const request = one<ReturnRequest>(
      db,
      "SELECT * FROM return_requests WHERE id = ?",
      returnId,
    );
    if (!request) throw new ValidationError("Return not found.");
    if (request.status !== "requested")
      throw new TransitionError("This return was already decided.");
    const order = one<Order>(
      db,
      "SELECT * FROM orders WHERE id = ?",
      request.order_id,
    )!;
    run(
      db,
      "UPDATE return_requests SET status = ? WHERE id = ?",
      approve ? "approved" : "rejected",
      returnId,
    );
    if (approve) {
      const lines = all<{ product_id: number; quantity: number }>(
        db,
        `SELECT l.product_id, rl.quantity FROM return_lines rl
        JOIN order_lines l ON l.id = rl.order_line_id WHERE rl.return_id = ? ORDER BY l.product_id`,
        returnId,
      );
      for (const line of lines)
        moveStock(db, line.product_id, line.quantity, "return", order.number);
      refund(
        db,
        order.user_id,
        order.id,
        request.refund_cents,
        `Return #${returnId} of ${order.number}`,
      );
      run(
        db,
        "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?",
        request.refund_cents,
        order.id,
      );
    }
    event(
      db,
      order.id,
      approve ? "return_approved" : "return_rejected",
      approve
        ? `Return approved, ${formatPrice(request.refund_cents)} refunded`
        : "Return rejected",
      now,
    );
  });
}

export function canViewOrder(
  user: { id: number; role: string },
  order: Pick<Order, "user_id">,
): boolean {
  return (
    user.role === "support" ||
    user.role === "manager" ||
    order.user_id === user.id
  );
}
