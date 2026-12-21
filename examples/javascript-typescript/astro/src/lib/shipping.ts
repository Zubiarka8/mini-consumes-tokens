import type { Database } from "./db.ts";
import { NotFoundError, ValidationError } from "./errors.ts";
import type { ShipmentStatus } from "./types.ts";

export class ShipmentFlow {
  static readonly NEXT: Record<ShipmentStatus, ShipmentStatus[]> = {
    pending: ["packed", "cancelled"],
    packed: ["in_transit", "cancelled"],
    in_transit: ["delivered"],
    delivered: [],
    cancelled: [],
  };

  private readonly db: Database;

  constructor(db: Database) {
    this.db = db;
  }

  canMove(from: ShipmentStatus, to: ShipmentStatus): boolean {
    return ShipmentFlow.NEXT[from].includes(to);
  }

  // Callers own the transaction; cancellation also releases stock, see orders.ts.
  move(
    orderId: number,
    to: ShipmentStatus,
    note: string = "",
    at: Date = new Date(),
  ): ShipmentStatus {
    const order = this.db
      .prepare("SELECT status FROM orders WHERE id = ?")
      .get(orderId) as { status: ShipmentStatus } | undefined;
    if (!order) throw new NotFoundError("Order not found.");
    if (!this.canMove(order.status, to))
      throw new ValidationError(
        `An order that is ${order.status.replace("_", " ")} cannot become ${to.replace("_", " ")}.`,
      );
    const stamp = at.toISOString();
    this.db
      .prepare(
        `
          UPDATE orders
          SET status = ?,
            tracking_number = CASE WHEN ? = 'in_transit' THEN ? ELSE tracking_number END,
            delivered_at = CASE WHEN ? = 'delivered' THEN ? ELSE delivered_at END
          WHERE id = ?
        `,
      )
      .run(to, to, trackingNumber(orderId), to, stamp, orderId);
    this.db
      .prepare(
        `
          INSERT INTO shipment_events (order_id, status, note, created_at)
          VALUES (?, ?, ?, ?)
        `,
      )
      .run(orderId, to, note, stamp);
    return to;
  }
}

export function trackingNumber(orderId: number): string {
  return `TRK${String(orderId).padStart(8, "0")}`;
}
