import type { Database } from "./db.ts";
import { ValidationError } from "./errors.ts";
import type { StockReason } from "./types.ts";

// Every stock change goes through here so the movement log always explains the current level.
export function moveStock(
  db: Database,
  productId: number,
  delta: number,
  reason: StockReason,
  reference: string,
  at: Date = new Date(),
): number {
  const row = db
    .prepare("SELECT stock, name FROM products WHERE id = ?")
    .get(productId) as { stock: number; name: string } | undefined;
  if (!row) throw new ValidationError("Unknown product.");
  const stock = row.stock + delta;
  if (stock < 0)
    throw new ValidationError(
      `Only ${row.stock} of ${row.name} left in stock.`,
    );
  db.prepare("UPDATE products SET stock = ? WHERE id = ?").run(
    stock,
    productId,
  );
  db.prepare(
    `
      INSERT INTO stock_movements (product_id, delta, reason, reference, created_at)
      VALUES (?,
    ` + "?, ?, ?, ?)",
  ).run(productId, delta, reason, reference, at.toISOString());
  return stock;
}

export function restock(
  db: Database,
  productId: number,
  quantity: number,
  reference: string = "manual restock",
): number {
  if (!Number.isInteger(quantity) || quantity <= 0)
    throw new ValidationError(
      "Restock quantity must be a positive whole number.",
    );
  return moveStock(db, productId, quantity, "restock", reference);
}

export function stockMovements(
  db: Database,
  productId: number,
): { delta: number; reason: StockReason; reference: string }[] {
  return db
    .prepare(
      `
        SELECT delta,
          reason,
          reference
        FROM stock_movements
        WHERE product_id = ?
        ORDER BY id
      `,
    )
    .all(productId)
    .map((row) => ({ ...row })) as never;
}
