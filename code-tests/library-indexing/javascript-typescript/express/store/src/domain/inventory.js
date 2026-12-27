import { nowIso } from "./db.js";
import { Conflict, NotFound, ValidationError } from "./errors.js";

export const STOCK_REASONS = ["sale", "cancellation", "return", "restock"];

// The only way stock changes: the movement row and the counter move together, inside the
// caller's transaction.
export function moveStock(db, productId, delta, reason, orderId = null) {
  if (!STOCK_REASONS.includes(reason))
    throw new ValidationError(`Unknown stock reason: ${reason}.`);
  if (!Number.isInteger(delta) || delta === 0)
    throw new ValidationError("Stock change must be a non-zero whole number.");
  const product = db
    .prepare("SELECT id, name, stock FROM products WHERE id = ?")
    .get(productId);
  if (!product) throw new NotFound("Product not found.");
  if (product.stock + delta < 0)
    throw new Conflict(
      `Only ${product.stock} of ${product.name} left in stock.`,
    );
  db.prepare("UPDATE products SET stock = stock + ? WHERE id = ?").run(
    delta,
    productId,
  );
  db.prepare(
    `
      INSERT INTO stock_movements (product_id, delta, reason, order_id, created_at)
      VALUES (?,
    ` + "?, ?, ?, ?)",
  ).run(productId, delta, reason, orderId, nowIso());
  return product.stock + delta;
}

export function stockMovements(db, productId) {
  return db
    .prepare(
      `
        SELECT delta,
          reason,
          order_id,
          created_at
        FROM stock_movements
        WHERE product_id = ?
      ` + "ORDER BY id",
    )
    .all(productId);
}
