import { getProduct, listProducts } from "./catalog.js";
import { Conflict, ValidationError } from "./errors.js";

/** Product reads and writes for the JSON API. */
export class ProductRepository {
  #db;

  constructor(db) {
    this.#db = db;
  }

  all(query, user) {
    return listProducts(this.#db, query, user);
  }

  bySlug(slug, user) {
    return getProduct(this.#db, slug, user);
  }

  // New products start with no stock: only a restock adds it, as a stock movement.
  insert({ slug, name, description, category, price_cents }) {
    const row = this.#db
      .prepare("SELECT id FROM categories WHERE slug = ?")
      .get(category);
    if (!row)
      throw new ValidationError("Please fix the highlighted fields.", {
        category: "No category has this slug.",
      });
    if (this.#db.prepare("SELECT 1 FROM products WHERE slug = ?").get(slug))
      throw new Conflict("A product with this slug already exists.", {
        slug: "This slug is taken.",
      });
    this.#db
      .prepare(
        `
          INSERT INTO products (slug, category_id, name, description, price_cents, stock)
          VALUES (?, ?, ?, ?, ?, 0)
        `,
      )
      .run(slug, row.id, name, description, price_cents);
    return this.bySlug(slug);
  }
}
