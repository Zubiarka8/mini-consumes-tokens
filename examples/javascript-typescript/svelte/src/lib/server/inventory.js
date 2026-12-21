import { transaction } from "./db.js";
import { ValidationError } from "./errors.js";

/** @typedef {'sale' | 'cancellation' | 'return' | 'restock'} StockReason */

/** Changes stock and records why; refuses to go below zero. @param {StockReason} reason */
export function moveStock(
  db,
  productId,
  delta,
  reason,
  orderId = null,
  at = new Date(),
) {
  const { changes } = db
    .prepare(
      "UPDATE products SET stock = stock + ? WHERE id = ? AND stock + ? >= 0",
    )
    .run(delta, productId, delta);
  if (!changes) {
    const product = db
      .prepare("SELECT name, stock FROM products WHERE id = ?")
      .get(productId);
    throw new ValidationError(
      product
        ? `Only ${product.stock} of ${product.name} left in stock.`
        : "Product not found.",
    );
  }
  db.prepare(
    `INSERT INTO stock_movements (product_id, delta, reason, order_id, created_at)
      VALUES (?, ?, ?, ?, ?)`,
  ).run(productId, delta, reason, orderId, at.toISOString());
}

export function restock(db, productId, quantity, at = new Date()) {
  if (!Number.isInteger(quantity) || quantity <= 0)
    throw new ValidationError(
      "Restock quantity must be a positive whole number.",
    );
  transaction(db, () =>
    moveStock(db, productId, quantity, "restock", null, at),
  );
}

export function stockMovements(db, productId) {
  return db
    .prepare(
      "SELECT delta, reason, order_id FROM stock_movements WHERE product_id = ? ORDER BY id",
    )
    .all(productId)
    .map((row) => ({ ...row }));
}
