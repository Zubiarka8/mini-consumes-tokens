import type { Database } from "./db.ts";
import { NotFoundError } from "./errors.ts";
import type {
  CatalogQuery,
  Category,
  Page,
  Product,
  ProductImage,
  SortKey,
} from "./types.ts";

export const PAGE_SIZE = 6;
export const PLACEHOLDER_IMAGE = "/icon.svg";
const ORDER_BY: Record<SortKey, string> = {
  name: "p.name",
  price_asc: "p.price_cents, p.name",
  price_desc: "p.price_cents DESC, p.name",
  newest: "p.id DESC",
};

interface ProductRow {
  id: number;
  slug: string;
  name: string;
  description: string;
  price_cents: number;
  stock: number;
  members_only: number;
  category_id: number;
  category_slug: string;
  category_name: string;
}

const SELECT_PRODUCT = `
  SELECT p.id,
    p.slug,
    p.name,
    p.description,
    p.price_cents,
    p.stock,
    p.members_only,
    c.id AS category_id,
    c.slug AS category_slug,
    c.name AS category_name
  FROM products p
  JOIN categories c ON c.id = p.category_id
`;

export function listCategories(db: Database): Category[] {
  return db
    .prepare("SELECT id, slug, name FROM categories ORDER BY name")
    .all() as unknown as Category[];
}

export function searchProducts(
  db: Database,
  query: CatalogQuery = {},
  pageSize: number = PAGE_SIZE,
): Page<Product> {
  const where: string[] = [];
  const params: (string | number)[] = [];
  if (query.search?.trim()) {
    where.push("(p.name LIKE ? OR p.description LIKE ?)");
    const like = `%${query.search.trim()}%`;
    params.push(like, like);
  }
  if (query.category) {
    where.push("c.slug = ?");
    params.push(query.category);
  }
  if (query.inStock) where.push("p.stock > 0");
  const filter = where.length ? ` WHERE ${where.join(" AND ")}` : "";
  const total = Number(
    (
      db
        .prepare(
          `
            SELECT COUNT(*) AS n
            FROM products p
            JOIN categories c ON c.id = p.category_id${filter}
          `,
        )
        .get(...params) as { n: number }
    ).n,
  );
  const pages = Math.max(1, Math.ceil(total / pageSize));
  const page = Math.min(Math.max(1, query.page ?? 1), pages);
  const rows = db
    .prepare(
      `${SELECT_PRODUCT}${filter} ORDER BY ${ORDER_BY[query.sort ?? "name"]} LIMIT ? OFFSET ?`,
    )
    .all(...params, pageSize, (page - 1) * pageSize) as unknown as ProductRow[];
  return { items: rows.map((row) => toProduct(db, row)), page, pages, total };
}

export function productBySlug(db: Database, slug: string): Product {
  const row = db.prepare(`${SELECT_PRODUCT} WHERE p.slug = ?`).get(slug) as
    ProductRow | undefined;
  if (!row) throw new NotFoundError("Product not found.");
  return toProduct(db, row);
}

export function productById(db: Database, id: number): Product {
  const row = db.prepare(`${SELECT_PRODUCT} WHERE p.id = ?`).get(id) as
    ProductRow | undefined;
  if (!row) throw new NotFoundError("Product not found.");
  return toProduct(db, row);
}

// Out-of-range gallery indexes fall back to the first photo.
export function galleryImage(
  product: Product,
  index: number,
): { image: ProductImage; index: number } {
  const safe =
    Number.isInteger(index) && index >= 0 && index < product.images.length
      ? index
      : 0;
  return { image: product.images[safe], index: safe };
}

function toProduct(db: Database, row: ProductRow): Product {
  const images = db
    .prepare(
      `
        SELECT src,
          alt
        FROM product_images
        WHERE product_id = ?
        ORDER BY position
      `,
    )
    .all(row.id) as unknown as ProductImage[];
  return {
    id: row.id,
    slug: row.slug,
    name: row.name,
    description: row.description,
    priceCents: row.price_cents,
    stock: row.stock,
    membersOnly: Boolean(row.members_only),
    category: {
      id: row.category_id,
      slug: row.category_slug,
      name: row.category_name,
    },
    images: images.length
      ? images.map((image) => ({ ...image }))
      : [{ src: PLACEHOLDER_IMAGE, alt: `${row.name} (no photo available)` }],
  };
}

export function favoriteIds(db: Database, userId: number): Set<number> {
  const rows = db
    .prepare("SELECT product_id FROM favorites WHERE user_id = ?")
    .all(userId) as { product_id: number }[];
  return new Set(rows.map((row) => row.product_id));
}

export function listFavorites(db: Database, userId: number): Product[] {
  const rows = db
    .prepare(
      `
        ${SELECT_PRODUCT}
        JOIN favorites f ON f.product_id = p.id
        WHERE f.user_id = ?
        ORDER BY p.name
      `,
    )
    .all(userId) as unknown as ProductRow[];
  return rows.map((row) => toProduct(db, row));
}

export function setFavorite(
  db: Database,
  userId: number,
  productId: number,
  favorite: boolean,
): boolean {
  productById(db, productId);
  if (favorite)
    db.prepare(
      "INSERT OR IGNORE INTO favorites (user_id, product_id) VALUES (?, ?)",
    ).run(userId, productId);
  else
    db.prepare(
      "DELETE FROM favorites WHERE user_id = ? AND product_id = ?",
    ).run(userId, productId);
  return favorite;
}
