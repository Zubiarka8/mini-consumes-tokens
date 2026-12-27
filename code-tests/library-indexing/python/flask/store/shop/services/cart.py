"""Guest carts live in the session, signed-in carts in the database; both share one interface."""

from ..errors import OutOfStock, StoreError
from ..validation import quantity_error
from .pricing import active_membership


class Cart:
    def quantities(self) -> dict[int, int]:
        raise NotImplementedError

    def set(self, product_id: int, quantity: int) -> None:
        raise NotImplementedError

    def clear(self) -> None:
        raise NotImplementedError

    def count(self) -> int:
        return sum(self.quantities().values())


class GuestCart(Cart):
    def __init__(self, session) -> None:
        self.session = session

    def quantities(self) -> dict[int, int]:
        return {int(pid): qty for pid, qty in self.session.get("cart", {}).items()}

    def set(self, product_id: int, quantity: int) -> None:
        items = self.session.get("cart", {})
        if quantity > 0:
            items[str(product_id)] = quantity
        else:
            items.pop(str(product_id), None)
        self.session["cart"] = items

    def clear(self) -> None:
        self.session.pop("cart", None)


class UserCart(Cart):
    def __init__(self, db, user_id: int) -> None:
        self.db, self.user_id = db, user_id

    def quantities(self) -> dict[int, int]:
        rows = self.db.execute(
            "SELECT product_id, quantity FROM cart_items WHERE user_id = ?", (self.user_id,)
        )
        return {row["product_id"]: row["quantity"] for row in rows}

    def set(self, product_id: int, quantity: int) -> None:
        if quantity > 0:
            self.db.execute(
                "INSERT INTO cart_items VALUES (?, ?, ?) ON CONFLICT(user_id, product_id) "
                "DO UPDATE SET quantity = excluded.quantity",
                (self.user_id, product_id, quantity),
            )
        else:
            self.db.execute(
                "DELETE FROM cart_items WHERE user_id = ? AND product_id = ?",
                (self.user_id, product_id),
            )

    def clear(self) -> None:
        self.db.execute("DELETE FROM cart_items WHERE user_id = ?", (self.user_id,))


def check_quantity(db, user_id: int | None, product_id: int, quantity: int):
    """Stock and members-only rules; returns the product row."""
    product = db.execute("SELECT * FROM products WHERE id = ?", (product_id,)).fetchone()
    if product is None:
        raise StoreError("Product not found.", field="product_id")
    if product["members_only"] and active_membership(db, user_id) is None:
        raise StoreError("This product is for premium members.", field="quantity", status=409)
    if quantity > product["stock"]:
        raise OutOfStock(
            "Out of stock." if product["stock"] == 0 else f"Only {product['stock']} left in stock.",
            field="quantity",
        )
    return product


def add_item(db, cart: Cart, user_id: int | None, product_id: int, raw_quantity: str) -> int:
    message = quantity_error(raw_quantity)
    if message:
        raise StoreError(message, field="quantity")
    total = cart.quantities().get(product_id, 0) + int(raw_quantity)
    check_quantity(db, user_id, product_id, total)
    cart.set(product_id, total)
    return total


def update_item(db, cart: Cart, user_id: int | None, product_id: int, raw_quantity: str) -> None:
    message = quantity_error(raw_quantity, minimum=0)
    if message:
        raise StoreError(message, field="quantity")
    quantity = int(raw_quantity)
    if quantity:
        check_quantity(db, user_id, product_id, quantity)
    cart.set(product_id, quantity)


def merge_guest_cart(db, guest: Cart, user_cart: Cart) -> None:
    """On login the guest items join the account cart, capped at stock; unusable ones are dropped."""
    for product_id, quantity in guest.quantities().items():
        product = db.execute("SELECT stock FROM products WHERE id = ?", (product_id,)).fetchone()
        if product is None:
            continue
        merged = min(user_cart.quantities().get(product_id, 0) + quantity, product["stock"])
        user_cart.set(product_id, merged)
    guest.clear()


def cart_lines(db, cart: Cart) -> list[dict]:
    lines = []
    for product_id, quantity in sorted(cart.quantities().items()):
        row = db.execute("SELECT * FROM products WHERE id = ?", (product_id,)).fetchone()
        if row:
            lines.append(
                {"product": row, "quantity": quantity, "total": row["price_cents"] * quantity}
            )
    return lines
