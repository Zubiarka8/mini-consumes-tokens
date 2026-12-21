import { all, getDb, one, run, type Db } from "./db.ts";

export interface ProductImage {
  file: string;
  alt: string;
}
export interface Product {
  id: number;
  slug: string;
  name: string;
  description: string;
  price_cents: number;
  stock: number;
  members_only: number;
  category: string;
  category_slug: string;
  images: ProductImage[];
}
export interface Category {
  id: number;
  slug: string;
  name: string;
}
export type Sort = "name" | "price-asc" | "price-desc";
export interface CatalogQuery {
  q?: string;
  category?: string;
  inStock?: boolean;
  sort?: Sort;
  page?: number;
}
export interface CatalogPage {
  items: Product[];
  page: number;
  pages: number;
  total: number;
}

export const PAGE_SIZE = 6;
export const PLACEHOLDER_IMAGE: ProductImage = {
  file: "/icon.svg",
  alt: "No photo yet",
};
const ORDER: Record<Sort, string> = {
  name: "p.name",
  "price-asc": "p.price_cents, p.name",
  "price-desc": "p.price_cents DESC, p.name",
};
const SELECT = `SELECT p.id,
    p.slug, p.name, p.description, p.price_cents, p.stock, p.members_only,
    c.name AS category, c.slug AS category_slug
  FROM products p JOIN categories c ON c.id = p.category_id`;

function withImages(db: Db, rows: Omit<Product, "images">[]): Product[] {
  return rows.map((row) => ({
    ...row,
    images: all<ProductImage>(
      db,
      "SELECT file, alt FROM product_images WHERE product_id = ? ORDER BY position",
      row.id,
    ),
  }));
}

export function coverImage(product: Product): ProductImage {
  return (
    product.images[0] ?? {
      ...PLACEHOLDER_IMAGE,
      alt: `${product.name} (no photo yet)`,
    }
  );
}

export function listCategories(db: Db = getDb()): Category[] {
  return all<Category>(
    db,
    "SELECT id, slug, name FROM categories ORDER BY name",
  );
}

export function searchProducts(
  query: CatalogQuery = {},
  db: Db = getDb(),
): CatalogPage {
  const where: string[] = [];
  const params: (string | number)[] = [];
  if (query.q?.trim()) {
    where.push(
      "(p.name LIKE ? ESCAPE '\\' OR p.description LIKE ? ESCAPE '\\')",
    );
    const like = `%${query.q.trim().replace(/[\\%_]/g, (char) => `\\${char}`)}%`;
    params.push(like, like);
  }
  if (query.category) {
    where.push("c.slug = ?");
    params.push(query.category);
  }
  if (query.inStock) where.push("p.stock > 0");
  const filter = where.length ? ` WHERE ${where.join(" AND ")}` : "";
  const total = one<{ n: number }>(
    db,
    `SELECT COUNT(*) AS n FROM products p JOIN categories c ON c.id = p.category_id${filter}`,
    ...params,
  )!.n;
  const pages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const page = Math.min(Math.max(1, Math.trunc(query.page ?? 1) || 1), pages);
  const rows = all<Omit<Product, "images">>(
    db,
    `${SELECT}${filter} ORDER BY ${ORDER[query.sort ?? "name"] ?? ORDER.name} LIMIT ? OFFSET ?`,
    ...params,
    PAGE_SIZE,
    (page - 1) * PAGE_SIZE,
  );
  return { items: withImages(db, rows), page, pages, total };
}

export function listProducts(db: Db = getDb()): Product[] {
  return withImages(db, all(db, `${SELECT} ORDER BY p.name`));
}

export function findProduct(
  slug: string,
  db: Db = getDb(),
): Product | undefined {
  const row = one<Omit<Product, "images">>(
    db,
    `${SELECT} WHERE p.slug = ?`,
    slug,
  );
  return row ? withImages(db, [row])[0] : undefined;
}

export function favoriteIds(db: Db, userId: number): Set<number> {
  return new Set(
    all<{ product_id: number }>(
      db,
      "SELECT product_id FROM favorites WHERE user_id = ?",
      userId,
    ).map((row) => row.product_id),
  );
}

export function listFavorites(db: Db, userId: number): Product[] {
  return withImages(
    db,
    all(
      db,
      `${SELECT} JOIN favorites f ON f.product_id = p.id WHERE f.user_id = ? ORDER BY p.name`,
      userId,
    ),
  );
}

// Returns true when the product is a favorite after the call.
export function toggleFavorite(
  db: Db,
  userId: number,
  productId: number,
): boolean {
  if (
    run(
      db,
      "DELETE FROM favorites WHERE user_id = ? AND product_id = ?",
      userId,
      productId,
    ).changes
  )
    return false;
  run(
    db,
    "INSERT INTO favorites (user_id, product_id) SELECT ?, id FROM products WHERE id = ?",
    userId,
    productId,
  );
  return true;
}
