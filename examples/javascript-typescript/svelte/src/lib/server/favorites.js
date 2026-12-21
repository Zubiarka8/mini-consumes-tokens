import { NotFoundError } from "./errors.js";

export function addFavorite(db, userId, productId) {
  if (!db.prepare("SELECT 1 FROM products WHERE id = ?").get(productId))
    throw new NotFoundError("Product not found.");
  db.prepare(
    "INSERT OR IGNORE INTO favorites (user_id, product_id) VALUES (?, ?)",
  ).run(userId, productId);
}

export function removeFavorite(db, userId, productId) {
  db.prepare("DELETE FROM favorites WHERE user_id = ? AND product_id = ?").run(
    userId,
    productId,
  );
}

/** @returns {boolean} whether the product is a favorite afterwards */
export function toggleFavorite(db, userId, productId) {
  if (favoriteIds(db, userId).has(productId)) {
    removeFavorite(db, userId, productId);
    return false;
  }
  addFavorite(db, userId, productId);
  return true;
}

/** @returns {Set<number>} */
export function favoriteIds(db, userId) {
  if (!userId) return new Set();
  return new Set(
    db
      .prepare("SELECT product_id FROM favorites WHERE user_id = ?")
      .all(userId)
      .map((row) => row.product_id),
  );
}

export function listFavorites(db, userId) {
  return db
    .prepare(
      `SELECT p.id, p.slug, p.name, p.price_cents AS price, p.stock FROM favorites f
    JOIN products p ON p.id = f.product_id WHERE f.user_id = ? ORDER BY p.name`,
    )
    .all(userId)
    .map((row) => ({ ...row }));
}
