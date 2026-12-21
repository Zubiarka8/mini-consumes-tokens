export const PAGE_SIZE = 6;
export const PLACEHOLDER_PHOTO = "/placeholder.svg";

const SORTS = {
  name: "p.name ASC",
  price_asc: "p.price_cents ASC, p.name",
  price_desc: "p.price_cents DESC, p.name",
  newest: "p.id DESC",
};

export function listProducts(
  db,
  { q = "", category = "", inStock = false, sort = "name", page = 1 } = {},
  pageSize = PAGE_SIZE,
) {
  const where = [];
  const params = [];
  const needle = String(q).trim().toLowerCase();
  if (needle) {
    where.push("(lower(p.name) LIKE ? OR lower(p.description) LIKE ?)");
    params.push(`%${needle}%`, `%${needle}%`);
  }
  if (category) {
    where.push("c.slug = ?");
    params.push(category);
  }
  if (inStock) where.push("p.stock > 0");
  const from = `FROM products p
    JOIN
      categories c ON c.id = p.category_id ${
        where.length
          ? `WHERE
      ${where.join(" AND ")}`
          : ""
      }`;
  const total = db.prepare(`SELECT count(*) AS n ${from}`).get(...params).n;
  const pages = Math.max(1, Math.ceil(total / pageSize));
  const current = Math.min(Math.max(1, Math.trunc(Number(page)) || 1), pages);
  const rows = db
    .prepare(
      `SELECT p.*, c.name AS category_name, c.slug AS category_slug,
      (SELECT file
        FROM product_photos ph
        WHERE ph.product_id = p.id
        ORDER BY position
        LIMIT 1) AS photo_file,
      (SELECT alt
        FROM product_photos ph
        WHERE ph.product_id = p.id
        ORDER BY position
        LIMIT 1) AS photo_alt
    ${from} ORDER BY ${SORTS[sort] ?? SORTS.name} LIMIT ? OFFSET ?`,
    )
    .all(...params, pageSize, (current - 1) * pageSize);
  return { items: rows.map(toCard), total, page: current, pages };
}

function toCard(row) {
  return {
    id: row.id,
    slug: row.slug,
    name: row.name,
    summary: row.summary,
    price: row.price_cents,
    stock: row.stock,
    membersOnly: Boolean(row.members_only),
    category: row.category_name,
    categorySlug: row.category_slug,
    photo: row.photo_file
      ? { src: `/photos/${row.photo_file}`, alt: row.photo_alt }
      : { src: PLACEHOLDER_PHOTO, alt: `No photo yet for ${row.name}` },
  };
}

export function findProduct(db, slug) {
  const row = db
    .prepare(
      `SELECT p.*, c.name AS category_name, c.slug AS category_slug FROM products p
    JOIN categories c ON c.id = p.category_id WHERE p.slug = ?`,
    )
    .get(slug);
  if (!row) return null;
  const photos = db
    .prepare(
      "SELECT file, alt FROM product_photos WHERE product_id = ? ORDER BY position",
    )
    .all(row.id)
    .map((photo) => ({ src: `/photos/${photo.file}`, alt: photo.alt }));
  return {
    ...toCard(row),
    description: row.description,
    photos: photos.length ? photos : [toCard(row).photo],
  };
}

export function listCategories(db) {
  return db
    .prepare("SELECT slug, name FROM categories ORDER BY name")
    .all()
    .map((row) => ({ ...row }));
}
