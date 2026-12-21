use crate::db::{StoreError, many, one};
use crate::models::{Image, Money, Product};
use rusqlite::{Connection, Row, params};

pub const PAGE_SIZE: i64 = 6;

#[derive(Debug, Default, Clone)]
pub struct Filter {
    pub q: String,
    pub category: String,
    pub in_stock: bool,
    pub sort: String,
    pub page: i64,
}

const SELECT: &str = "SELECT p.id, c.name, p.name, p.slug, p.description, p.short_description, p.price_cents, p.stock, p.members_only
    FROM products p JOIN categories c ON c.id = p.category_id";

fn to_product(row: &Row) -> rusqlite::Result<Product> {
    let price_cents = row.get(6)?;
    Ok(Product {
        id: row.get(0)?,
        category: row.get(1)?,
        name: row.get(2)?,
        slug: row.get(3)?,
        description: row.get(4)?,
        short_description: row.get(5)?,
        price_cents,
        price: Money::format(price_cents),
        stock: row.get(7)?,
        members_only: row.get::<_, i64>(8)? == 1,
        images: Vec::new(),
    })
}

fn with_images(conn: &Connection, mut products: Vec<Product>) -> Result<Vec<Product>, StoreError> {
    for product in &mut products {
        product.images = many(
            conn,
            "SELECT path, alt_text FROM product_images WHERE product_id = ? ORDER BY position",
            [product.id],
            |r| {
                Ok(Image {
                    path: r.get(0)?,
                    alt_text: r.get(1)?,
                })
            },
        )?;
    }
    Ok(products)
}

/// Returns one page of products and the number of pages.
pub fn search(conn: &Connection, filter: &Filter) -> Result<(Vec<Product>, i64), StoreError> {
    let like = format!(
        "%{}%",
        filter
            .q
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let order = match filter.sort.as_str() {
        "price_asc" => "p.price_cents ASC, p.id",
        "price_desc" => "p.price_cents DESC, p.id",
        _ => "p.name COLLATE NOCASE, p.id",
    };
    let wheres = "(p.name LIKE ?1 ESCAPE '\\' OR p.description LIKE ?1 ESCAPE '\\') AND (?2 = '' OR c.slug = ?2) AND (?3 = 0 OR p.stock > 0)";
    let args = params![like, filter.category, filter.in_stock];
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM products p JOIN categories c ON c.id = p.category_id WHERE {wheres}"), args, |r| r.get(0))?;
    let pages = ((total + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
    let offset = (filter.page.clamp(1, pages) - 1) * PAGE_SIZE;
    let products = many(
        conn,
        &format!("{SELECT} WHERE {wheres} ORDER BY {order} LIMIT {PAGE_SIZE} OFFSET {offset}"),
        args,
        to_product,
    )?;
    Ok((with_images(conn, products)?, pages))
}

pub fn by_slug(conn: &Connection, slug: &str) -> Result<Option<Product>, StoreError> {
    let found = many(
        conn,
        &format!("{SELECT} WHERE p.slug = ?"),
        [slug],
        to_product,
    )?;
    Ok(with_images(conn, found)?.into_iter().next())
}

pub fn by_id(conn: &Connection, id: i64) -> Result<Option<Product>, StoreError> {
    let found = many(conn, &format!("{SELECT} WHERE p.id = ?"), [id], to_product)?;
    Ok(with_images(conn, found)?.into_iter().next())
}

pub fn all(conn: &Connection) -> Result<Vec<Product>, StoreError> {
    with_images(
        conn,
        many(conn, &format!("{SELECT} ORDER BY p.id"), [], to_product)?,
    )
}

pub fn categories(conn: &Connection) -> Result<Vec<(String, String)>, StoreError> {
    many(
        conn,
        "SELECT slug, name FROM categories ORDER BY name",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

pub fn favorite_ids(conn: &Connection, user_id: i64) -> Result<Vec<i64>, StoreError> {
    many(
        conn,
        "SELECT product_id FROM favorites WHERE user_id = ?",
        [user_id],
        |r| r.get(0),
    )
}

pub fn favorites(conn: &Connection, user_id: i64) -> Result<Vec<Product>, StoreError> {
    with_images(
        conn,
        many(
            conn,
            &format!(
                "{SELECT} JOIN favorites f ON f.product_id = p.id WHERE f.user_id = ? ORDER BY f.id"
            ),
            [user_id],
            to_product,
        )?,
    )
}

pub fn set_favorite(
    conn: &Connection,
    user_id: i64,
    product_id: i64,
    on: bool,
) -> Result<(), StoreError> {
    if by_id(conn, product_id)?.is_none() {
        return Err(StoreError::new("That product does not exist."));
    }
    if on {
        conn.execute(
            "INSERT OR IGNORE INTO favorites (user_id, product_id) VALUES (?, ?)",
            [user_id, product_id],
        )?;
    } else {
        conn.execute(
            "DELETE FROM favorites WHERE user_id = ? AND product_id = ?",
            [user_id, product_id],
        )?;
    }
    Ok(())
}

pub fn exists(conn: &Connection, id: i64) -> Result<bool, StoreError> {
    Ok(one(
        conn,
        "SELECT 1 FROM products WHERE id = ?",
        [id],
        |_| Ok(()),
    )?
    .is_some())
}

/// Existing orders keep the price they were placed at; only the catalog changes.
pub fn set_price(conn: &Connection, product_id: i64, cents: i64) -> Result<(), StoreError> {
    if conn.execute(
        "UPDATE products SET price_cents = ? WHERE id = ?",
        params![cents, product_id],
    )? == 0
    {
        return Err(StoreError::new("That product does not exist."));
    }
    Ok(())
}
