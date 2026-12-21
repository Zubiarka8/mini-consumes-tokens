import {
  all,
  HttpError,
  iso,
  one,
  run,
  transaction,
  type Database,
  type Row,
} from "./db.ts";
import type { User } from "./accounts.ts";

export type StockReason = "sale" | "cancellation" | "return" | "restock";
export interface CatalogQuery {
  q?: string;
  category?: string;
  inStock?: boolean;
  sort?: string;
  page?: number;
}

export const PAGE_SIZE = 6;
const SORTS: Record<string, string> = {
  name: "products.name",
  price: "products.price_cents",
  "-price": "products.price_cents DESC",
};
export const PLACEHOLDER_IMAGE = {
  path: "/placeholder.svg",
  alt: "No photo available yet",
  credit: "",
};

export function listCategories(db: Database): Row[] {
  return all(db, "SELECT slug, name FROM categories ORDER BY name");
}

export function searchProducts(
  db: Database,
  query: CatalogQuery,
  user: User | null = null,
) {
  const where = ["1 = 1"];
  const params: any[] = [];
  if (query.q?.trim()) {
    where.push("(products.name LIKE ? OR products.description LIKE ?)");
    params.push(`%${query.q.trim()}%`, `%${query.q.trim()}%`);
  }
  if (query.category) {
    where.push("categories.slug = ?");
    params.push(query.category);
  }
  if (query.inStock) where.push("products.stock > 0");
  const order = SORTS[query.sort ?? "name"] ?? SORTS.name;
  const total = (
    one(
      db,
      `
        SELECT COUNT(*) AS n
        FROM products
        JOIN categories ON categories.id = products.category_id
        WHERE ${where.join(" AND ")}
      `,
      ...params,
    ) as Row
  ).n as number;
  const pages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const page = Math.min(Math.max(1, Math.trunc(query.page ?? 1) || 1), pages);
  const rows = all(
    db,
    `
      SELECT products.*,
        categories.slug AS category
      FROM products
      JOIN categories ON categories.id = products.category_id
      WHERE ${where.join(" AND ")}
      ORDER BY ${order},
        products.id
      LIMIT ?
      OFFSET ?
    `,
    ...params,
    PAGE_SIZE,
    (page - 1) * PAGE_SIZE,
  );
  return {
    items: rows.map((row) => present(db, row, user)),
    page,
    pages,
    total,
  };
}

export function getProduct(
  db: Database,
  slug: string,
  user: User | null = null,
) {
  const row = one(
    db,
    `
      SELECT products.*,
        categories.slug AS category
      FROM products
      JOIN categories ON categories.id = products.category_id
      WHERE products.slug = ?
    `,
    slug,
  );
  if (!row) throw new HttpError(404, "Product not found.");
  return present(db, row, user);
}

function present(db: Database, row: Row, user: User | null) {
  const images = all(
    db,
    `
      SELECT path,
        alt,
        credit
      FROM product_images
      WHERE product_id = ?
      ORDER BY position
    `,
    row.id,
  );
  return {
    id: row.id,
    slug: row.slug,
    name: row.name,
    description: row.description,
    category: row.category,
    priceCents: row.price_cents,
    stock: row.stock,
    membersOnly: Boolean(row.members_only),
    images: images.length ? images : [PLACEHOLDER_IMAGE],
    favorite: user
      ? Boolean(
          one(
            db,
            "SELECT 1 FROM favorites WHERE user_id = ? AND product_id = ?",
            user.id,
            row.id,
          ),
        )
      : false,
  };
}

/** The only writer of `products.stock`: every change leaves a movement with its reason. */
export function moveStock(
  db: Database,
  productId: number,
  delta: number,
  reason: StockReason,
  reference: string,
  at = new Date(),
): number {
  return transaction(db, () => {
    const product = one(
      db,
      "SELECT name, stock FROM products WHERE id = ?",
      productId,
    );
    if (!product) throw new HttpError(404, "Product not found.");
    if (product.stock + delta < 0)
      throw new HttpError(
        409,
        `Only ${product.stock} of ${product.name} left in stock.`,
      );
    db.prepare("UPDATE products SET stock = stock + ? WHERE id = ?").run(
      delta,
      productId,
    );
    run(
      db,
      `
        INSERT INTO stock_movements (product_id, delta, reason, reference, created_at)
        VALUES
      ` + "(?, ?, ?, ?, ?)",
      productId,
      delta,
      reason,
      reference,
      iso(at),
    );
    return product.stock + delta;
  });
}

export function restock(
  db: Database,
  slug: string,
  quantity: number,
  reference = "manual restock",
): number {
  if (!Number.isInteger(quantity) || quantity <= 0)
    throw new HttpError(400, "Restock by a whole number above zero.");
  return moveStock(db, getProduct(db, slug).id, quantity, "restock", reference);
}

export function stockMovements(db: Database, slug: string): Row[] {
  return all(
    db,
    `
      SELECT delta,
        reason,
        reference,
        created_at
      FROM stock_movements
      WHERE product_id = ?
      ORDER BY id
    `,
    getProduct(db, slug).id,
  );
}

export function listFavorites(db: Database, user: User) {
  return all(
    db,
    `
      SELECT products.*,
        categories.slug AS category
      FROM favorites
      JOIN products ON products.id = favorites.product_id
      JOIN categories ON categories.id = products.category_id
      WHERE favorites.user_id = ?
      ORDER BY products.name
    `,
    user.id,
  ).map((row) => present(db, row, user));
}

export function setFavorite(
  db: Database,
  user: User,
  slug: string,
  favorite: boolean,
): boolean {
  const product = getProduct(db, slug);
  db.prepare(
    favorite
      ? "INSERT OR IGNORE INTO favorites (user_id, product_id) VALUES (?, ?)"
      : "DELETE FROM favorites WHERE user_id = ? AND product_id = ?",
  ).run(user.id, product.id);
  return favorite;
}
