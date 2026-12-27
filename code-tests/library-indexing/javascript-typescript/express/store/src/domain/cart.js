import { randomBytes } from "node:crypto";
import { transaction } from "./db.js";
import {
  Conflict,
  NotFound,
  PermissionDenied,
  ValidationError,
} from "./errors.js";
import { quantityError, wholeNumber } from "../shared/validation.js";
import { activeMembership, priceLines } from "./promotions.js";

// A cart belongs to a user or to a guest token kept in a cookie, never both.
export function findCart(db, { user = null, guestToken = null }) {
  if (user)
    return (
      db.prepare("SELECT * FROM carts WHERE user_id = ?").get(user.id) ?? null
    );
  return guestToken
    ? (db
        .prepare("SELECT * FROM carts WHERE guest_token = ?")
        .get(guestToken) ?? null)
    : null;
}

export function ensureCart(db, owner) {
  const existing = findCart(db, owner);
  if (existing) return existing;
  const guestToken = owner.user
    ? null
    : (owner.guestToken ?? randomBytes(18).toString("base64url"));
  const { lastInsertRowid } = db
    .prepare("INSERT INTO carts (user_id, guest_token) VALUES (?, ?)")
    .run(owner.user?.id ?? null, guestToken);
  return db
    .prepare("SELECT * FROM carts WHERE id = ?")
    .get(Number(lastInsertRowid));
}

export function cartLines(db, cart) {
  if (!cart) return [];
  return db
    .prepare(
      `
        SELECT products.id AS product_id,
          products.slug,
          products.name,
          products.price_cents AS unit_price_cents,
          products.stock,
          products.members_only,
          cart_items.quantity
        FROM cart_items
        JOIN products ON products.id = cart_items.product_id
        WHERE cart_id = ?
        ORDER BY products.id
      `,
    )
    .all(cart.id);
}

export function cartSummary(db, owner, couponCode = "") {
  const cart = findCart(db, owner);
  const lines = cartLines(db, cart);
  const summary = {
    guest_token: cart?.guest_token ?? null,
    lines,
    coupon_error: null,
  };
  try {
    return { ...summary, ...priceLines(db, lines, owner.user, couponCode) };
  } catch (error) {
    if (!(error instanceof ValidationError)) throw error;
    return {
      ...summary,
      ...priceLines(db, lines, owner.user),
      coupon_error: error.message,
    };
  }
}

function checkQuantity(db, owner, product, quantity) {
  if (!Number.isInteger(quantity) || quantity < 1)
    throw new ValidationError("Quantity must be at least 1.");
  if (product.members_only && !activeMembership(db, owner.user)) {
    throw new PermissionDenied(`${product.name} is for members only.`);
  }
  if (quantity > product.stock) {
    throw new Conflict(
      product.stock
        ? `Only ${product.stock} of ${product.name} in stock.`
        : `${product.name} is out of stock.`,
    );
  }
}

export function addToCart(db, owner, slug, quantity = 1) {
  const invalid = quantityError(quantity);
  if (invalid) throw new ValidationError(invalid, { quantity: invalid });
  quantity = wholeNumber(quantity);
  const product = db.prepare("SELECT * FROM products WHERE slug = ?").get(slug);
  if (!product) throw new NotFound("Product not found.");
  return transaction(db, () => {
    const cart = ensureCart(db, owner);
    const current = db
      .prepare(
        "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
      )
      .get(cart.id, product.id);
    const total = (current?.quantity ?? 0) + Number(quantity);
    checkQuantity(db, owner, product, total);
    db.prepare(
      `
        INSERT INTO cart_items (cart_id, product_id, quantity)
        VALUES (?, ?, ?)
        ON CONFLICT (cart_id, product_id) DO UPDATE
        SET quantity = excluded.quantity
      `,
    ).run(cart.id, product.id, total);
    return {
      cart,
      message: `Added ${quantity} × ${product.name} to your cart.`,
    };
  });
}

export function updateCartLine(db, owner, slug, quantity) {
  const cart = findCart(db, owner);
  const product = db.prepare("SELECT * FROM products WHERE slug = ?").get(slug);
  if (!cart || !product) throw new NotFound("That item is not in your cart.");
  // Only an explicit 0 removes the line; "", null or 1.5 are malformed and change nothing.
  const invalid = quantityError(quantity, { min: 0 });
  if (invalid) throw new ValidationError(invalid, { quantity: invalid });
  quantity = wholeNumber(quantity);
  if (quantity === 0) return removeCartLine(db, owner, slug);
  checkQuantity(db, owner, product, quantity);
  const { changes } = db
    .prepare(
      `
        UPDATE cart_items
        SET quantity = ?
        WHERE cart_id = ? AND product_id = ?
      `,
    )
    .run(quantity, cart.id, product.id);
  if (!changes) throw new NotFound("That item is not in your cart.");
}

export function removeCartLine(db, owner, slug) {
  const cart = findCart(db, owner);
  if (!cart) return;
  db.prepare(
    `
      DELETE FROM cart_items
      WHERE cart_id = ? AND product_id = (SELECT id FROM products WHERE
    ` + "slug = ?)",
  ).run(cart.id, slug);
}

export function emptyCart(db, owner) {
  const cart = findCart(db, owner);
  if (cart) db.prepare("DELETE FROM cart_items WHERE cart_id = ?").run(cart.id);
}

// On login the guest lines move into the account cart, capped at current stock.
export function mergeGuestCart(db, user, guestToken) {
  if (!guestToken) return;
  transaction(db, () => {
    const guest = findCart(db, { guestToken });
    if (!guest) return;
    const account = ensureCart(db, { user });
    for (const line of cartLines(db, guest)) {
      const current = db
        .prepare(
          "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
        )
        .get(account.id, line.product_id);
      const quantity = Math.min(
        (current?.quantity ?? 0) + line.quantity,
        line.stock,
      );
      if (quantity < 1) continue;
      db.prepare(
        `
          INSERT INTO cart_items (cart_id, product_id, quantity)
          VALUES (?, ?, ?)
          ON CONFLICT (cart_id, product_id) DO UPDATE
          SET quantity = excluded.quantity
        `,
      ).run(account.id, line.product_id, quantity);
    }
    db.prepare("DELETE FROM carts WHERE id = ?").run(guest.id);
  });
}
