import { randomBytes } from "node:crypto";
import { insert, transaction } from "./db.js";
import { NotFoundError, ValidationError } from "./errors.js";

/** @typedef {{ userId?: number | null, token?: string | null }} CartOwner */

export function newCartToken() {
  return randomBytes(18).toString("base64url");
}

/** Finds or creates the cart of a signed-in user or a guest token. */
export function cartFor(db, { userId = null, token = null }) {
  const [column, value] = userId ? ["user_id", userId] : ["token", token];
  if (!value) throw new ValidationError("A cart needs an owner.");
  const row = db.prepare(`SELECT id FROM carts WHERE ${column} = ?`).get(value);
  return row
    ? row.id
    : insert(db, `INSERT INTO carts (${column}) VALUES (?)`, value);
}

/** Lines in product id order, which is also the stock-locking order at checkout. */
export function getCartLines(db, cartId) {
  return db
    .prepare(
      `SELECT i.product_id, i.quantity, p.slug, p.name, p.price_cents, p.stock, p.members_only,
      i.quantity * p.price_cents AS line_cents
    FROM cart_items i
      JOIN products p ON p.id = i.product_id
      WHERE i.cart_id = ?
      ORDER BY i.product_id`,
    )
    .all(cartId)
    .map((row) => ({ ...row }));
}

export function cartCount(db, cartId) {
  return db
    .prepare(
      "SELECT coalesce(sum(quantity), 0) AS n FROM cart_items WHERE cart_id = ?",
    )
    .get(cartId).n;
}

function checkedProduct(db, productId, quantity, member) {
  if (!Number.isInteger(quantity) || quantity < 0)
    throw new ValidationError("Quantity must be a whole number.");
  const product = db
    .prepare("SELECT * FROM products WHERE id = ?")
    .get(productId);
  if (!product) throw new NotFoundError("Product not found.");
  if (product.members_only && !member)
    throw new ValidationError(`${product.name} is for members only.`);
  if (quantity > product.stock) {
    throw new ValidationError(
      product.stock
        ? `Only ${product.stock} of ${product.name} left in stock.`
        : `${product.name} is out of stock.`,
    );
  }
  return product;
}

/** @returns {string} feedback for the shopper */
export function addItem(db, cartId, productId, quantity = 1, member = false) {
  return transaction(db, () => {
    const current =
      db
        .prepare(
          "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
        )
        .get(cartId, productId)?.quantity ?? 0;
    const product = checkedProduct(db, productId, current + quantity, member);
    db.prepare(
      `INSERT INTO cart_items (cart_id, product_id, quantity) VALUES (?, ?, ?)
      ON CONFLICT (cart_id, product_id) DO UPDATE SET quantity = excluded.quantity`,
    ).run(cartId, productId, current + quantity);
    return `Added ${quantity} × ${product.name} to your cart.`;
  });
}

export function setQuantity(db, cartId, productId, quantity, member = false) {
  if (quantity === 0) return removeItem(db, cartId, productId);
  checkedProduct(db, productId, quantity, member);
  db.prepare(
    "UPDATE cart_items SET quantity = ? WHERE cart_id = ? AND product_id = ?",
  ).run(quantity, cartId, productId);
}

export function removeItem(db, cartId, productId) {
  db.prepare("DELETE FROM cart_items WHERE cart_id = ? AND product_id = ?").run(
    cartId,
    productId,
  );
}

export function clearCart(db, cartId) {
  db.prepare("DELETE FROM cart_items WHERE cart_id = ?").run(cartId);
}

/** Moves a guest cart into the account cart on login, capping each line at current stock. */
export function mergeGuestCart(db, token, userId) {
  if (!token) return;
  transaction(db, () => {
    const guest = db.prepare("SELECT id FROM carts WHERE token = ?").get(token);
    if (!guest) return;
    const target = cartFor(db, { userId });
    for (const line of getCartLines(db, guest.id)) {
      const existing =
        db
          .prepare(
            "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
          )
          .get(target, line.product_id)?.quantity ?? 0;
      const quantity = Math.min(existing + line.quantity, line.stock);
      if (quantity > 0) {
        db.prepare(
          `INSERT INTO cart_items (cart_id, product_id, quantity) VALUES (?, ?, ?)
          ON CONFLICT (cart_id, product_id) DO UPDATE SET quantity = excluded.quantity`,
        ).run(target, line.product_id, quantity);
      }
    }
    db.prepare("DELETE FROM carts WHERE id = ?").run(guest.id);
  });
}
