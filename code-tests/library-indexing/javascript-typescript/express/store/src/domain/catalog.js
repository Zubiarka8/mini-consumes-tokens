import _ from "lodash";
import { requireRole, requireUser } from "./accounts.js";
import { transaction } from "./db.js";
import { NotFound, ValidationError } from "./errors.js";
import { moveStock } from "./inventory.js";
import { validateRestock, wholeNumber } from "../shared/validation.js";

export const PAGE_SIZE = 6;
export const PLACEHOLDER_IMAGE = {
  path: "/icon.svg",
  alt_text: "Product photo coming soon",
};
const SORTS = {
  name: "products.name",
  price: "products.price_cents",
  "-price": "products.price_cents DESC",
};

export function listCategories(db) {
  return db.prepare("SELECT slug, name FROM categories ORDER BY name").all();
}

export function listProducts(
  db,
  { q = "", category = "", inStock = false, sort = "name", page = 1 } = {},
  user = null,
) {
  const where = [];
  const params = [];
  if (q.trim()) {
    where.push("(products.name LIKE ? OR products.description LIKE ?)");
    params.push(`%${q.trim()}%`, `%${q.trim()}%`);
  }
  if (category) {
    where.push("categories.slug = ?");
    params.push(category);
  }
  if (inStock) where.push("products.stock > 0");
  const clause = where.length ? `WHERE ${where.join(" AND ")}` : "";
  const from = `FROM products JOIN categories ON categories.id = products.category_id ${clause}`;
  const total = db
    .prepare(
      `
        SELECT COUNT(*) AS count ${from}
      `,
    )
    .get(...params).count;
  const pages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const current = Math.min(Math.max(1, Number.parseInt(page, 10) || 1), pages);
  const rows = db
    .prepare(
      `
        SELECT products.*,
          categories.name AS category ${from}
        ORDER BY ${SORTS[sort] ?? SORTS.name},
          products.id
        LIMIT ?
        OFFSET ?
      `,
    )
    .all(...params, PAGE_SIZE, (current - 1) * PAGE_SIZE);
  return {
    items: _.map(rows, (row) => decorate(db, row, user)),
    page: current,
    pages,
    total,
  };
}

export function getProduct(db, slug, user = null) {
  const row = db
    .prepare(
      `
        SELECT products.*,
          categories.name AS category
        FROM products
        JOIN categories ON
      ` + "categories.id = products.category_id WHERE products.slug = ?",
    )
    .get(slug);
  if (!row) throw new NotFound("Product not found.");
  return decorate(db, row, user);
}

function decorate(db, row, user) {
  const images = db
    .prepare(
      `
        SELECT path,
          alt_text
        FROM product_images
        WHERE product_id = ?
        ORDER BY position
      `,
    )
    .all(row.id);
  const favorite =
    user &&
    db
      .prepare("SELECT 1 FROM favorites WHERE user_id = ? AND product_id = ?")
      .get(user.id, row.id);
  return {
    id: row.id,
    slug: row.slug,
    name: row.name,
    description: row.description,
    category: row.category,
    price_cents: row.price_cents,
    stock: row.stock,
    members_only: Boolean(row.members_only),
    images: images.length
      ? images
      : [
          {
            ...PLACEHOLDER_IMAGE,
            alt_text: `${row.name}: ${PLACEHOLDER_IMAGE.alt_text}`,
          },
        ],
    favorite: Boolean(favorite),
  };
}

export function listFavorites(db, user) {
  requireUser(user);
  const slugs = db
    .prepare(
      `
        SELECT products.slug
        FROM favorites
        JOIN products ON products.id = favorites.product_id
        WHERE user_id = ?
        ORDER BY products.name
      `,
    )
    .all(user.id);
  return slugs.map(({ slug }) => getProduct(db, slug, user));
}

export function setFavorite(db, user, slug, favorite = true) {
  requireUser(user);
  const product = getProduct(db, slug);
  const sql = favorite
    ? "INSERT OR IGNORE INTO favorites (user_id, product_id) VALUES (?, ?)"
    : "DELETE FROM favorites WHERE user_id = ? AND product_id = ?";
  db.prepare(sql).run(user.id, product.id);
  return { slug, favorite };
}

export function restock(db, user, slug, quantity) {
  requireRole(user, "manager");
  const errors = validateRestock({ slug, quantity });
  if (Object.keys(errors).length)
    throw new ValidationError("Please fix the highlighted fields.", errors);
  const product = db
    .prepare("SELECT id FROM products WHERE slug = ?")
    .get(slug);
  if (!product)
    throw new NotFound("Product not found.", {
      slug: "No product has this slug.",
    });
  return transaction(db, () => ({
    slug,
    stock: moveStock(db, product.id, wholeNumber(quantity), "restock"),
  }));
}
