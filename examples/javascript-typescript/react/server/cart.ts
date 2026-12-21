import { randomBytes } from "node:crypto";
import {
  all,
  HttpError,
  one,
  run,
  transaction,
  type Database,
  type Row,
} from "./db.ts";
import type { User } from "./accounts.ts";
import { getProduct } from "./catalog.ts";
import { activeMembership, priceCart } from "./promotions.ts";

/** Who owns the cart: a signed-in user, or a guest identified by the cart cookie. */
export interface CartOwner {
  user: User | null;
  token?: string;
}

export function cartId(
  db: Database,
  owner: CartOwner,
  create = true,
): number | null {
  const row = owner.user
    ? one(db, "SELECT id FROM carts WHERE user_id = ?", owner.user.id)
    : owner.token
      ? one(db, "SELECT id FROM carts WHERE token = ?", owner.token)
      : undefined;
  if (row || !create) return row?.id ?? null;
  if (owner.user)
    return run(db, "INSERT INTO carts (user_id) VALUES (?)", owner.user.id);
  owner.token ??= randomBytes(18).toString("base64url");
  return run(db, "INSERT INTO carts (token) VALUES (?)", owner.token);
}

export function cartLines(db: Database, id: number | null): Row[] {
  if (id === null) return [];
  return all(
    db,
    `
      SELECT products.id AS productId,
        products.slug,
        products.name,
        products.price_cents AS priceCents,
        products.stock,
        products.members_only AS membersOnly,
        cart_items.quantity
      FROM cart_items
      JOIN products ON products.id = cart_items.product_id
      WHERE cart_id = ?
      ORDER BY products.id
    `,
    id,
  );
}

export function viewCart(db: Database, owner: CartOwner, couponCode = "") {
  const lines = cartLines(db, cartId(db, owner, false));
  const subtotal = lines.reduce(
    (sum, line) => sum + line.priceCents * line.quantity,
    0,
  );
  let couponError: string | null = null;
  let quote;
  try {
    quote = priceCart(db, owner.user, subtotal, couponCode);
  } catch (error) {
    if (!(error instanceof HttpError)) throw error;
    couponError = error.message;
    quote = priceCart(db, owner.user, subtotal);
  }
  return {
    lines,
    quote,
    couponError,
    count: lines.reduce((sum, line) => sum + line.quantity, 0),
  };
}

/** Sets a line to `quantity` (0 removes it) after the stock and members-only checks. */
export function setQuantity(
  db: Database,
  owner: CartOwner,
  slug: string,
  quantity: number,
  add = false,
) {
  if (!Number.isInteger(quantity) || quantity < 0)
    throw new HttpError(400, "Choose a whole quantity.");
  return transaction(db, () => {
    const product = getProduct(db, slug);
    if (product.membersOnly && !activeMembership(db, owner.user)) {
      throw new HttpError(403, `${product.name} is for members only.`);
    }
    const id = cartId(db, owner) as number;
    const current = one(
      db,
      "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
      id,
      product.id,
    );
    const wanted = add ? (current?.quantity ?? 0) + quantity : quantity;
    if (wanted > product.stock) {
      throw new HttpError(
        409,
        product.stock
          ? `Only ${product.stock} of ${product.name} left in stock.`
          : `${product.name} is out of stock.`,
      );
    }
    if (wanted === 0)
      db.prepare(
        "DELETE FROM cart_items WHERE cart_id = ? AND product_id = ?",
      ).run(id, product.id);
    else
      db.prepare(
        `
          INSERT INTO cart_items (cart_id, product_id, quantity)
          VALUES (?, ?, ?)
          ON CONFLICT (cart_id, product_id) DO UPDATE
          SET quantity = excluded.quantity
        `,
      ).run(id, product.id, wanted);
    return viewCart(db, owner);
  });
}

export function emptyCart(db: Database, owner: CartOwner): void {
  const id = cartId(db, owner, false);
  if (id !== null)
    db.prepare("DELETE FROM cart_items WHERE cart_id = ?").run(id);
}

/** On login the guest lines join the account cart; quantities add up but never exceed stock. */
export function mergeGuestCart(
  db: Database,
  token: string | undefined,
  user: User,
): void {
  if (!token) return;
  transaction(db, () => {
    const guestId = cartId(db, { user: null, token }, false);
    if (guestId === null) return;
    const accountId = cartId(db, { user }) as number;
    for (const line of cartLines(db, guestId).filter(
      (line) => line.stock > 0,
    )) {
      db.prepare(
        `
          INSERT INTO cart_items (cart_id, product_id, quantity)
          VALUES (?, ?, MIN(?, ?))
          ON CONFLICT (cart_id, product_id) DO UPDATE
          SET quantity = MIN(quantity + excluded.quantity, ?)
        `,
      ).run(accountId, line.productId, line.quantity, line.stock, line.stock);
    }
    db.prepare("DELETE FROM carts WHERE id = ?").run(guestId);
  });
}
