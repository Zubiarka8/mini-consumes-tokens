import { all, one, run, transaction, type Db } from "./db.ts";
import { StockError, ValidationError } from "./errors.ts";

export interface CartLine {
  product_id: number;
  slug: string;
  name: string;
  price_cents: number;
  quantity: number;
  stock: number;
  members_only: number;
  image: string | null;
}

export function cartForUser(db: Db, userId: number): number {
  run(db, "INSERT OR IGNORE INTO carts (user_id) VALUES (?)", userId);
  return one<{ id: number }>(
    db,
    "SELECT id FROM carts WHERE user_id = ?",
    userId,
  )!.id;
}

export function cartForToken(
  db: Db,
  token: string,
  create: boolean = false,
): number | null {
  if (create) run(db, "INSERT OR IGNORE INTO carts (token) VALUES (?)", token);
  return (
    one<{ id: number }>(db, "SELECT id FROM carts WHERE token = ?", token)
      ?.id ?? null
  );
}

export function cartLines(db: Db, cartId: number | null): CartLine[] {
  if (cartId === null) return [];
  return all<CartLine>(
    db,
    `SELECT p.id AS product_id, p.slug, p.name, p.price_cents, i.quantity, p.stock, p.members_only,
      (SELECT file FROM product_images WHERE product_id = p.id ORDER BY position LIMIT 1) AS image
    FROM cart_items i JOIN products p ON p.id = i.product_id WHERE i.cart_id = ? ORDER BY p.id`,
    cartId,
  );
}

export function cartCount(db: Db, cartId: number | null): number {
  return cartLines(db, cartId).reduce((sum, line) => sum + line.quantity, 0);
}

export function addToCart(
  db: Db,
  cartId: number,
  productId: number,
  quantity: number = 1,
  member: boolean = false,
): string {
  if (!Number.isInteger(quantity) || quantity < 1)
    throw new ValidationError("Choose a quantity of at least 1.");
  return transaction(db, () => {
    const product = one<{ name: string; stock: number; members_only: number }>(
      db,
      "SELECT name, stock, members_only FROM products WHERE id = ?",
      productId,
    );
    if (!product) throw new ValidationError("That product does not exist.");
    if (product.members_only && !member)
      throw new ValidationError(`${product.name} is for members only.`);
    const current =
      one<{ quantity: number }>(
        db,
        "SELECT quantity FROM cart_items WHERE cart_id = ? AND product_id = ?",
        cartId,
        productId,
      )?.quantity ?? 0;
    if (current + quantity > product.stock) {
      throw new StockError(
        product.stock === 0
          ? `${product.name} is out of stock.`
          : `Only ${product.stock} of ${product.name} in stock.`,
      );
    }
    run(
      db,
      `INSERT INTO cart_items (cart_id, product_id, quantity) VALUES (?, ?, ?)
      ON CONFLICT (cart_id, product_id) DO UPDATE SET quantity = quantity + excluded.quantity`,
      cartId,
      productId,
      quantity,
    );
    return `Added ${quantity} × ${product.name} to your cart.`;
  });
}

export function setQuantity(
  db: Db,
  cartId: number,
  productId: number,
  quantity: number,
): void {
  if (!Number.isInteger(quantity) || quantity < 0)
    throw new ValidationError("Choose a quantity of 0 or more.");
  if (quantity === 0) return removeFromCart(db, cartId, productId);
  const stock =
    one<{ stock: number }>(
      db,
      "SELECT stock FROM products WHERE id = ?",
      productId,
    )?.stock ?? 0;
  if (quantity > stock) throw new StockError(`Only ${stock} in stock.`);
  run(
    db,
    "UPDATE cart_items SET quantity = ? WHERE cart_id = ? AND product_id = ?",
    quantity,
    cartId,
    productId,
  );
}

export function removeFromCart(
  db: Db,
  cartId: number,
  productId: number,
): void {
  run(
    db,
    "DELETE FROM cart_items WHERE cart_id = ? AND product_id = ?",
    cartId,
    productId,
  );
}

export function emptyCart(db: Db, cartId: number): void {
  run(db, "DELETE FROM cart_items WHERE cart_id = ?", cartId);
}

// Moves a guest cart into the account cart; combined quantities never exceed stock.
export function mergeGuestCart(
  db: Db,
  guestToken: string,
  userId: number,
): number {
  return transaction(db, () => {
    const guestId = cartForToken(db, guestToken);
    const userCart = cartForUser(db, userId);
    if (guestId === null) return userCart;
    for (const line of cartLines(db, guestId).filter(
      (item) => item.stock > 0,
    )) {
      run(
        db,
        `INSERT INTO cart_items (cart_id, product_id, quantity) VALUES (?, ?, MIN(?, ?))
        ON CONFLICT (cart_id, product_id) DO UPDATE
          SET quantity = MIN(quantity + excluded.quantity, ?)`,
        userCart,
        line.product_id,
        line.quantity,
        line.stock,
        line.stock,
      );
    }
    run(db, "DELETE FROM cart_items WHERE cart_id = ?", guestId);
    run(db, "DELETE FROM carts WHERE id = ?", guestId);
    return userCart;
  });
}
