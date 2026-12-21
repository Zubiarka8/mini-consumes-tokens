import type { Db } from "./db.ts";
import { NotFoundError } from "./errors.ts";

// Module default; listProducts' parameter of the same name shadows it.
export const pageSize = 6;

export type SortKey = "name" | "price_asc" | "price_desc";

export interface ProductFilters {
  q?: string;
  category?: string;
  inStock?: boolean;
  sort?: SortKey;
  page?: number;
}

export interface ProductSummary {
  id: number;
  slug: string;
  name: string;
  description: string;
  price_cents: number;
  stock: number;
  members_only: number;
  category: string;
  image: string | null;
  image_alt: string | null;
}

export interface ProductImage {
  path: string;
  alt_text: string;
  credit: string;
}

const ORDER_BY: Record<SortKey, string> = {
  name: "p.name",
  price_asc: "p.price_cents, p.name",
  price_desc: "p.price_cents DESC, p.name",
};

const SUMMARY = `SELECT p.id,
    p.slug, p.name, p.description, p.price_cents, p.stock, p.members_only,
    c.name AS category,
  (SELECT path FROM product_images i WHERE i.product_id = p.id ORDER BY position LIMIT 1) AS image,
  (SELECT alt_text
    FROM product_images i
    WHERE i.product_id = p.id
    ORDER BY position
    LIMIT 1) AS image_alt
  FROM products p JOIN categories c ON c.id = p.category_id`;

export function listCategories(db: Db): { slug: string; name: string }[] {
  return db
    .prepare("SELECT slug, name FROM categories ORDER BY name")
    .all() as { slug: string; name: string }[];
}

export function listProducts(
  db: Db,
  filters: ProductFilters = {},
  pageSize = 6,
): { items: ProductSummary[]; total: number; page: number; pages: number } {
  const where: string[] = [];
  const params: (string | number)[] = [];
  const needle = String(filters.q ?? "")
    .trim()
    .toLowerCase();
  if (needle) {
    where.push(
      "(lower(p.name) LIKE ? ESCAPE '\\' OR lower(p.description) LIKE ? ESCAPE '\\')",
    );
    const pattern = `%${needle.replace(/[\\%_]/g, (char) => `\\${char}`)}%`;
    params.push(pattern, pattern);
  }
  if (filters.category) {
    where.push("c.slug = ?");
    params.push(filters.category);
  }
  if (filters.inStock) where.push("p.stock > 0");
  const clause = where.length ? ` WHERE ${where.join(" AND ")}` : "";
  const total = (
    db
      .prepare(
        `SELECT COUNT(*) AS n FROM products p JOIN categories c ON c.id = p.category_id${clause}`,
      )
      .get(...params) as { n: number }
  ).n;
  const pages = Math.max(1, Math.ceil(total / pageSize));
  const page = Math.min(
    Math.max(1, Math.trunc(Number(filters.page) || 1)),
    pages,
  );
  const order = ORDER_BY[filters.sort ?? "name"] ?? ORDER_BY.name;
  const items = db
    .prepare(`${SUMMARY}${clause} ORDER BY ${order} LIMIT ? OFFSET ?`)
    .all(
      ...params,
      pageSize,
      (page - 1) * pageSize,
    ) as unknown as ProductSummary[];
  return { items, total, page, pages };
}

export function findProduct(
  db: Db,
  slug: string,
): (ProductSummary & { images: ProductImage[] }) | null {
  const product = db.prepare(`${SUMMARY} WHERE p.slug = ?`).get(slug) as
    ProductSummary | undefined;
  if (!product) return null;
  const images = db
    .prepare(
      "SELECT path, alt_text, credit FROM product_images WHERE product_id = ? ORDER BY position",
    )
    .all(product.id) as unknown as ProductImage[];
  return { ...product, images };
}

export function favoriteIds(db: Db, userId: number): number[] {
  return (
    db
      .prepare(
        "SELECT product_id FROM favorites WHERE user_id = ? ORDER BY product_id",
      )
      .all(userId) as { product_id: number }[]
  ).map((row) => row.product_id);
}

export function listFavorites(db: Db, userId: number): ProductSummary[] {
  return db
    .prepare(
      `${SUMMARY} JOIN favorites f ON f.product_id = p.id WHERE f.user_id = ? ORDER BY p.name`,
    )
    .all(userId) as unknown as ProductSummary[];
}

export function addFavorite(db: Db, userId: number, productId: number): void {
  if (!db.prepare("SELECT 1 FROM products WHERE id = ?").get(productId))
    throw new NotFoundError("Product");
  db.prepare(
    "INSERT OR IGNORE INTO favorites (user_id, product_id) VALUES (?, ?)",
  ).run(userId, productId);
}

export function removeFavorite(
  db: Db,
  userId: number,
  productId: number,
): void {
  db.prepare("DELETE FROM favorites WHERE user_id = ? AND product_id = ?").run(
    userId,
    productId,
  );
}
