import type { Db } from "./db.ts";
import { transaction } from "./db.ts";
import type { User } from "./accounts.ts";
import { quantityError } from "../../shared/validation.ts";
import { ForbiddenError, NotFoundError, StoreError } from "./errors.ts";

export interface CartLine {
  product_id: number;
  slug: string;
  name: string;
  quantity: number;
  unit_price_cents: number;
  stock: number;
  members_only: number;
  image: string | null;
}

export function cartFor(
  db: Db,
  owner: { userId?: number | null; guestToken?: string | null },
  create = false,
): number | null {
  const [column, value] = owner.userId
    ? ["user_id", owner.userId]
    : ["guest_token", owner.guestToken];
  if (!value) return null;
  const row = db
    .prepare(`SELECT id FROM carts WHERE ${column} = ?`)
    .get(value) as { id: number } | undefined;
  if (row || !create) return row?.id ?? null;
  return Number(
    db.prepare(`INSERT INTO carts (${column}) VALUES (?)`).run(value)
      .lastInsertRowid,
  );
}

export function cartLines(db: Db, cartId: number | null): CartLine[] {
  if (!cartId) return [];
  return db
    .prepare(
      `SELECT p.id AS product_id,
          p.slug, p.name, ci.quantity, p.price_cents AS unit_price_cents,
          p.stock, p.members_only,
      (SELECT path
        FROM product_images i
        WHERE i.product_id = p.id
        ORDER BY position
        LIMIT 1) AS image
    FROM cart_items ci JOIN products p ON p.id = ci.product_id WHERE ci.cart_id = ? ORDER BY p.id`,
    )
    .all(cartId) as unknown as CartLine[];
}

export function setCartItem(
  db: Db,
  cartId: number,
  productId: number,
  quantity: number,
  user: User | null = null,
): number {
  const invalid = quantityError(quantity, { min: 0 });
  if (invalid) throw new StoreError(invalid, 400, "quantity");
  const product = db
    .prepare("SELECT name, stock, members_only FROM products WHERE id = ?")
    .get(productId) as
    { name: string; stock: number; members_only: number } | undefined;
  if (!product) throw new NotFoundError("Product");
  if (quantity === 0) {
    db.prepare(
      "DELETE FROM cart_items WHERE cart_id = ? AND product_id = ?",
    ).run(cartId, productId);
    return 0;
  }
  if (product.members_only && !user?.plan_code)
    throw new ForbiddenError(`${product.name} is for members only`);
  if (quantity > product.stock) {
    throw new StoreError(
      product.stock
        ? `Only ${product.stock} of ${product.name} in stock`
        : `${product.name} is out of stock`,
      409,
      "quantity",
    );
  }
  db.prepare(
    `INSERT INTO cart_items (cart_id, product_id, quantity) VALUES (?, ?, ?)
    ON CONFLICT (cart_id, product_id) DO UPDATE SET quantity = excluded.quantity`,
  ).run(cartId, productId, quantity);
  return quantity;
}

export function addToCart(
  db: Db,
  cartId: number,
  productId: number,
  quantity = 1,
  user: User | null = null,
): number {
  const current = db
    .prepare(
      "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
    )
    .get(cartId, productId) as { quantity: number } | undefined;
  return setCartItem(
    db,
    cartId,
    productId,
    (current?.quantity ?? 0) + quantity,
    user,
  );
}

export function emptyCart(db: Db, cartId: number): void {
  db.prepare("DELETE FROM cart_items WHERE cart_id = ?").run(cartId);
}

// Guest items join the account cart; quantities add up but never pass current stock.
export function mergeGuestCart(
  db: Db,
  guestToken: string | undefined,
  userId: number,
): number {
  return transaction(db, () => {
    const guestCart = cartFor(db, { guestToken });
    if (!guestCart) return 0;
    const target = cartFor(db, { userId }, true) as number;
    const lines = cartLines(db, guestCart);
    for (const line of lines) {
      const current = db
        .prepare(
          "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
        )
        .get(target, line.product_id) as { quantity: number } | undefined;
      const quantity = Math.min(
        line.stock,
        (current?.quantity ?? 0) + line.quantity,
      );
      if (quantity > 0) {
        db.prepare(
          `INSERT INTO cart_items (cart_id, product_id, quantity) VALUES (?, ?, ?)
          ON CONFLICT (cart_id, product_id) DO UPDATE SET quantity = excluded.quantity`,
        ).run(target, line.product_id, quantity);
      }
    }
    db.prepare("DELETE FROM carts WHERE id = ?").run(guestCart);
    return lines.length;
  });
}
