import { randomBytes } from "node:crypto";
import { insertId, transaction, type Database } from "./db.ts";
import { ForbiddenError, ValidationError } from "./errors.ts";
import { productById } from "./catalog.ts";
import { membershipPlan } from "./promotions.ts";
import type { CartLine } from "./types.ts";

export interface CartOwner {
  userId: number | null;
  token: string | null;
}

export function newCartToken(): string {
  return randomBytes(16).toString("hex");
}

export function cartId(
  db: Database,
  owner: CartOwner,
  create: boolean = false,
): number | null {
  const row = (
    owner.userId !== null
      ? db.prepare("SELECT id FROM carts WHERE user_id = ?").get(owner.userId)
      : owner.token
        ? db.prepare("SELECT id FROM carts WHERE token = ?").get(owner.token)
        : undefined
  ) as { id: number } | undefined;
  if (row) return row.id;
  if (!create) return null;
  if (owner.userId === null && !owner.token)
    throw new ValidationError("Cart token missing.");
  return insertId(
    db
      .prepare("INSERT INTO carts (user_id, token) VALUES (?, ?)")
      .run(owner.userId, owner.userId === null ? owner.token : null),
  );
}

export function cartLines(db: Database, owner: CartOwner): CartLine[] {
  const id = cartId(db, owner);
  if (id === null) return [];
  const rows = db
    .prepare(
      `
        SELECT ci.product_id AS productId,
          ci.quantity
        FROM cart_items ci
        WHERE ci.cart_id = ?
        ORDER BY ci.product_id
      `,
    )
    .all(id) as { productId: number; quantity: number }[];
  return rows.map(({ productId, quantity }) => {
    const product = productById(db, productId);
    return {
      productId,
      slug: product.slug,
      name: product.name,
      unitPriceCents: product.priceCents,
      quantity,
      stock: product.stock,
      image: product.images[0],
    };
  });
}

export function cartCount(db: Database, owner: CartOwner): number {
  return cartLines(db, owner).reduce((sum, line) => sum + line.quantity, 0);
}

export function addToCart(
  db: Database,
  owner: CartOwner,
  productId: number,
  quantity: number = 1,
): number {
  if (!Number.isInteger(quantity) || quantity < 1)
    throw new ValidationError("Quantity must be at least 1.");
  const product = productById(db, productId);
  if (product.membersOnly && !membershipPlan(db, owner.userId))
    throw new ForbiddenError(`${product.name} is for members only.`);
  return transaction(db, () => {
    const id = cartId(db, owner, true)!;
    const current =
      (
        db
          .prepare(
            "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
          )
          .get(id, productId) as { quantity: number } | undefined
      )?.quantity ?? 0;
    const wanted = current + quantity;
    if (wanted > product.stock) {
      throw new ValidationError(
        product.stock === 0
          ? `${product.name} is out of stock.`
          : `Only ${product.stock} of ${product.name} available.`,
      );
    }
    db.prepare(
      `
        INSERT INTO cart_items (cart_id, product_id, quantity)
        VALUES (?, ?, ?)
        ON CONFLICT (cart_id, product_id) DO UPDATE
        SET quantity = excluded.quantity
      `,
    ).run(id, productId, wanted);
    return wanted;
  });
}

export function updateCartLine(
  db: Database,
  owner: CartOwner,
  productId: number,
  quantity: number,
): void {
  const id = cartId(db, owner);
  if (id === null) return;
  if (quantity <= 0) return removeCartLine(db, owner, productId);
  const product = productById(db, productId);
  if (quantity > product.stock)
    throw new ValidationError(
      `Only ${product.stock} of ${product.name} available.`,
    );
  db.prepare(
    `
      UPDATE cart_items
      SET quantity = ?
      WHERE cart_id = ? AND product_id = ?
    `,
  ).run(quantity, id, productId);
}

export function removeCartLine(
  db: Database,
  owner: CartOwner,
  productId: number,
): void {
  db.prepare("DELETE FROM cart_items WHERE cart_id = ? AND product_id = ?").run(
    cartId(db, owner) ?? -1,
    productId,
  );
}

export function emptyCart(db: Database, owner: CartOwner): void {
  db.prepare("DELETE FROM cart_items WHERE cart_id = ?").run(
    cartId(db, owner) ?? -1,
  );
}

// On login the guest lines move into the account cart, capped at the stock on hand.
export function mergeGuestCart(
  db: Database,
  token: string,
  userId: number,
): number {
  return transaction(db, () => {
    const guest = cartId(db, { userId: null, token });
    if (guest === null) return 0;
    const target = cartId(db, { userId, token: null }, true)!;
    const lines = db
      .prepare(
        `
          SELECT ci.product_id,
            ci.quantity,
            p.stock
          FROM cart_items ci
          JOIN products p ON p.id = ci.product_id
          WHERE ci.cart_id = ?
        `,
      )
      .all(guest) as { product_id: number; quantity: number; stock: number }[];
    for (const line of lines) {
      const current =
        (
          db
            .prepare(
              "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
            )
            .get(target, line.product_id) as { quantity: number } | undefined
        )?.quantity ?? 0;
      const quantity = Math.min(current + line.quantity, line.stock);
      if (quantity > 0) {
        db.prepare(
          `
            INSERT INTO cart_items (cart_id, product_id, quantity)
            VALUES (?, ?, ?)
            ON CONFLICT (cart_id, product_id) DO UPDATE
            SET quantity = excluded.quantity
          `,
        ).run(target, line.product_id, quantity);
      }
    }
    db.prepare("DELETE FROM carts WHERE id = ?").run(guest);
    return lines.length;
  });
}
