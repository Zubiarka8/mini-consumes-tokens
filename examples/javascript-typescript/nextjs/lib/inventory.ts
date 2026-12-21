import { StockError } from "./errors.ts";
import { run, type Db } from "./db.ts";

export type StockReason = "sale" | "cancellation" | "return" | "restock";

export function moveStock(
  db: Db,
  productId: number,
  delta: number,
  reason: StockReason,
  ref: string,
): void {
  const { changes } = run(
    db,
    "UPDATE products SET stock = stock + ? WHERE id = ? AND stock + ? >= 0",
    delta,
    productId,
    delta,
  );
  if (changes !== 1) throw new StockError("Not enough stock for this change.");
  run(
    db,
    `INSERT INTO stock_movements (product_id, delta, reason, ref, created_at)
      VALUES (?, ?, ?, ?, ?)`,
    productId,
    delta,
    reason,
    ref,
    new Date().toISOString(),
  );
}
