import re
from dataclasses import asdict

from ..errors import StoreError
from ..models import Page, Product
from ..validation import required

SORTS = {
    "name": "p.name COLLATE NOCASE",
    "price_asc": "p.price_cents, p.name",
    "price_desc": "p.price_cents DESC, p.name",
}


def as_product(row) -> Product:
    return Product(
        id=row["id"],
        name=row["name"],
        price_cents=row["price_cents"],
        stock=row["stock"],
        members_only=bool(row["members_only"]),
        category=row["category"],
        description=row["description"],
    )


def search_products(
    db, query="", category="", in_stock=False, sort="name", page=1, page_size=6
) -> Page:
    """Search name and description; every filter is a bound parameter."""
    where, args = ["1 = 1"], []
    term = query.strip()
    if term:
        like = f"%{term.replace('%', '').replace('_', '')}%"
        where.append("(p.name LIKE ? OR p.description LIKE ?)")
        args += [like, like]
    if category:
        where.append("c.slug = ?")
        args.append(category)
    if in_stock:
        where.append("p.stock > 0")
    base = "FROM products p JOIN categories c ON c.id = p.category_id WHERE " + " AND ".join(where)
    total = db.execute(f"SELECT COUNT(*) {base}", args).fetchone()[0]
    pages = max(1, -(-total // page_size))
    number = min(max(page, 1), pages)
    rows = db.execute(
        f"SELECT p.*, c.name AS category {base} ORDER BY {SORTS.get(sort, SORTS['name'])} "
        "LIMIT ? OFFSET ?",
        args + [page_size, (number - 1) * page_size],
    ).fetchall()
    return Page([as_product(row) for row in rows], number, pages, total)


def find_product(db, product_id: int) -> Product | None:
    row = db.execute(
        "SELECT p.*, c.name AS category FROM products p JOIN categories c ON c.id = p.category_id "
        "WHERE p.id = ?",
        (product_id,),
    ).fetchone()
    return as_product(row) if row else None


def list_images(db, product_id: int) -> list:
    return db.execute(
        "SELECT path, alt_text FROM product_images WHERE product_id = ? ORDER BY position",
        (product_id,),
    ).fetchall()


def list_categories(db) -> list:
    return db.execute("SELECT name, slug FROM categories ORDER BY name").fetchall()


def cover_images(db, product_ids) -> dict:
    """First photo per product for catalog cards; missing ones use the placeholder."""
    covers = {}
    for product_id in product_ids:
        rows = list_images(db, product_id)
        covers[product_id] = rows[0] if rows else None
    return covers


class ProductRepository:
    """Catalog reads and inserts over one connection, returning plain dicts."""

    def __init__(self, db) -> None:
        self.db = db

    def all(self, min_price: int = 0) -> list[dict]:
        rows = self.db.execute(
            "SELECT p.*, c.name AS category FROM products p JOIN categories c "
            "ON c.id = p.category_id WHERE p.price_cents >= ? ORDER BY p.name",
            (min_price,),
        )
        return [asdict(as_product(row)) for row in rows]

    def by_id(self, product_id: int) -> dict | None:
        product = find_product(self.db, product_id)
        return asdict(product) if product else None

    def insert(self, name, price_cents, category) -> dict:
        name = name.strip() if isinstance(name, str) else ""
        message = required(name, "a product name")
        if message:
            raise StoreError(message, field="name")
        # type() rather than isinstance: JSON true must not count as the number 1.
        if type(price_cents) is not int or not 0 <= price_cents <= 10_000_000:
            raise StoreError("Enter a price in cents, from 0 to 10000000.", field="price_cents")
        row = self.db.execute(
            "SELECT id FROM categories WHERE slug = ?", (str(category),)
        ).fetchone()
        if row is None:
            raise StoreError("Choose an existing category.", field="category")
        slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
        if not slug or self.db.execute("SELECT 1 FROM products WHERE slug = ?", (slug,)).fetchone():
            raise StoreError("Choose a different product name.", field="name", status=409)
        product_id = self.db.execute(
            "INSERT INTO products (category_id, name, slug, description, price_cents, stock) "
            "VALUES (?, ?, ?, ?, ?, 0)",
            (row["id"], name, slug, f"{name}.", price_cents),
        ).lastrowid
        return self.by_id(product_id)
