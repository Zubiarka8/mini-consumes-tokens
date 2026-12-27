from ..errors import StoreError


def favorite_ids(db, user_id: int | None) -> set[int]:
    if user_id is None:
        return set()
    rows = db.execute("SELECT product_id FROM favorites WHERE user_id = ?", (user_id,))
    return {row["product_id"] for row in rows}


def set_favorite(db, user_id: int, product_id: int, wanted: bool) -> None:
    if db.execute("SELECT 1 FROM products WHERE id = ?", (product_id,)).fetchone() is None:
        raise StoreError("Product not found.")
    if wanted:
        db.execute("INSERT OR IGNORE INTO favorites VALUES (?, ?)", (user_id, product_id))
    else:
        db.execute(
            "DELETE FROM favorites WHERE user_id = ? AND product_id = ?", (user_id, product_id)
        )


def favorite_products(db, user_id: int) -> list:
    return db.execute(
        "SELECT p.* , c.name AS category FROM favorites f JOIN products p ON p.id = f.product_id "
        "JOIN categories c ON c.id = p.category_id WHERE f.user_id = ? ORDER BY p.name",
        (user_id,),
    ).fetchall()
