import type { Db } from "./db.ts";
import { isoNow, transaction } from "./db.ts";
import { validateRestock } from "../../shared/validation.ts";
import { NotFoundError, rejectInvalid, StoreError } from "./errors.ts";

export type StockReason = "sale" | "cancellation" | "return" | "restock";

// Every stock change goes through here so it is recorded as a movement and never goes negative.
export function adjustStock(
  db: Db,
  productId: number,
  delta: number,
  reason: StockReason,
  orderId: number | null = null,
  now = new Date(),
): number {
  return transaction(db, () => {
    const product = db
      .prepare("SELECT name, stock FROM products WHERE id = ?")
      .get(productId) as { name: string; stock: number } | undefined;
    if (!product) throw new NotFoundError("Product");
    if (product.stock + delta < 0)
      throw new StoreError(
        `Only ${product.stock} of ${product.name} left in stock`,
        409,
      );
    db.prepare("UPDATE products SET stock = stock + ? WHERE id = ?").run(
      delta,
      productId,
    );
    db.prepare(
      `INSERT INTO stock_movements (product_id, delta, reason, order_id, created_at)
        VALUES (?, ?, ?, ?, ?)`,
    ).run(productId, delta, reason, orderId, isoNow(now));
    return product.stock + delta;
  });
}

export function restock(
  db: Db,
  productId: unknown,
  quantity: unknown,
  now = new Date(),
): number {
  rejectInvalid(validateRestock({ productId, quantity }));
  return adjustStock(
    db,
    Number(productId),
    Number(quantity),
    "restock",
    null,
    now,
  );
}

export function stockMovements(
  db: Db,
  productId: number,
): { delta: number; reason: StockReason; order_id: number | null }[] {
  return db
    .prepare(
      "SELECT delta, reason, order_id FROM stock_movements WHERE product_id = ? ORDER BY id",
    )
    .all(productId) as never;
}

export function listStock(
  db: Db,
): { id: number; name: string; stock: number }[] {
  return db
    .prepare("SELECT id, name, stock FROM products ORDER BY name")
    .all() as { id: number; name: string; stock: number }[];
}
