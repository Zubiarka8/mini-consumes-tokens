from .. import clock
from ..errors import OutOfStock


def lock_products(db, product_ids) -> dict:
    """Read rows in ascending id order. Callers hold the write lock (`transaction()`),
    and the fixed order keeps multi-product updates consistent if the lock is ever finer."""
    rows = {}
    for product_id in sorted(set(product_ids)):
        rows[product_id] = db.execute(
            "SELECT * FROM products WHERE id = ?", (product_id,)
        ).fetchone()
    return rows


def move_stock(db, product_id: int, delta: int, reason: str, reference: str = "") -> None:
    """Every stock change goes through here so it leaves a movement; stock never goes below 0."""
    changed = db.execute(
        "UPDATE products SET stock = stock + ? WHERE id = ? AND stock + ? >= 0",
        (delta, product_id, delta),
    ).rowcount
    if not changed:
        raise OutOfStock("Not enough stock.", field="quantity")
    db.execute(
        "INSERT INTO stock_movements (product_id, delta, reason, reference, created_at) "
        "VALUES (?, ?, ?, ?, ?)",
        (product_id, delta, reason, reference, clock.stamp()),
    )
