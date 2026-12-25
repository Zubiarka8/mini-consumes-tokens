"""Deterministic fictional data. Safe to run repeatedly; it also resets demo passwords."""

import secrets

from . import clock
from .db import transaction
from .errors import StoreError
from .services import accounts, shipping
from .services.cart import UserCart
from .services.checkout import place_order
from .validation import password_error

EPOCH = "2026-01-01T00:00:00"
FAR_FUTURE = "2030-01-01T00:00:00"
TEST_CARD = "4242 4242 4242 4242"

CATALOG = {
    ("Stationery", "stationery"): [
        ("Dot Grid Notebook", 550, 40, False),
        ("Fountain Pen", 2800, 12, False),
        ("Brass Pencil Case", 1990, 0, False),
        ("Archival Ink Set", 3400, 6, True),
    ],
    ("Kitchen", "kitchen"): [
        ("Enamel Mug", 1200, 30, False),
        ("Pour-over Kettle", 4850, 8, False),
        ("Walnut Cutting Board", 3900, 5, False),
        ("Copper Saucepan", 12900, 3, True),
    ],
    ("Outdoors", "outdoors"): [
        ("Trail Water Bottle", 1600, 25, False),
        ("Wool Beanie", 2200, 18, False),
        ("Compact Tent", 18900, 2, False),
        ("Field Binoculars", 9500, 4, False),
    ],
}
# Alt text per bundled photo, in gallery order (credits: static/img/photos/CREDITS.md).
PHOTOS = {
    "dot-grid-notebook": [
        "Close-up of a spiral notebook binding",
        "Hand writing in an open notebook",
    ],
    "fountain-pen": ["Close-up of a two-tone fountain pen nib", "Fountain pen writing on paper"],
    "brass-pencil-case": ["Assorted school pencil cases", "Pencil case filled with pencils"],
    "archival-ink-set": ["Old glass inkwell", "Decorative metal inkwell"],
    "enamel-mug": ["White enamel mug", "Enamel mug on a table"],
    "pour-over-kettle": ["Cast iron tea kettle", "Pour-over coffee setup with a kettle"],
    "walnut-cutting-board": ["Wooden cutting board", "Chopping onions on a wooden cutting board"],
    "trail-water-bottle": ["Several reusable water bottles"],
    "wool-beanie": ["Knit cap with a matching loop scarf", "Knit cap with a neck warmer"],
    "compact-tent": ["Dome tent at a lakeside campsite", "Tent pitched beside a mountain trail"],
    "field-binoculars": ["Pair of binoculars", "Compact 8x30 binoculars"],
}
USERS = [
    # email, name, role, membership plan code
    ("maria.manager@storefront.example", "Maria", "manager", None),
    ("sam.support@storefront.example", "Sam", "support", None),
    ("alice@storefront.example", "Alice", "customer", None),
    ("bruno@storefront.example", "Bruno", "customer", "plus"),
]


def make_password(password: str | None) -> tuple[str, bool]:
    """The given password, or a generated all-digit one. Returns (password, generated)."""
    if password is None:
        return "".join(secrets.choice("0123456789") for _ in range(12)), True
    message = password_error(password)
    if message:
        raise StoreError(message, field="password")
    return password, False


def seed(db, password: str) -> str:
    """Create or refresh everything; returns the sample order number."""
    with transaction():
        for (name, slug), items in CATALOG.items():
            db.execute(
                "INSERT INTO categories (name, slug) VALUES (?, ?) ON CONFLICT(slug) DO UPDATE "
                "SET name = excluded.name",
                (name, slug),
            )
            category_id = db.execute(
                "SELECT id FROM categories WHERE slug = ?", (slug,)
            ).fetchone()[0]
            for item, price, stock, members_only in items:
                seed_product(db, category_id, name, item, price, stock, members_only)
        seed_promotions(db)
        for email, name, role, plan in USERS:
            seed_user(db, email, name, role, plan, password)
    return seed_sample_order(db)


def seed_product(db, category_id, category, name, price, stock, members_only) -> None:
    slug = name.lower().replace(" ", "-")
    existing = db.execute("SELECT id FROM products WHERE slug = ?", (slug,)).fetchone()
    description = f"{name}, part of our {category.lower()} range."
    if existing:
        # Prices and descriptions are refreshed; stock is left to the movement ledger.
        db.execute(
            "UPDATE products SET price_cents = ?, description = ?, members_only = ? WHERE id = ?",
            (price, description, int(members_only), existing[0]),
        )
        product_id = existing[0]
    else:
        product_id = db.execute(
            "INSERT INTO products (category_id, name, slug, description, price_cents, stock, "
            "members_only) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (category_id, name, slug, description, price, stock, int(members_only)),
        ).lastrowid
        if stock:
            db.execute(
                "INSERT INTO stock_movements (product_id, delta, reason, reference, created_at) "
                "VALUES (?, ?, 'restock', 'seed', ?)",
                (product_id, stock, EPOCH),
            )
    db.execute("DELETE FROM product_images WHERE product_id = ?", (product_id,))
    for position, alt in enumerate(PHOTOS.get(slug, [])):
        db.execute(
            "INSERT INTO product_images (product_id, position, path, alt_text) VALUES (?, ?, ?, ?)",
            (product_id, position, f"img/photos/{slug}-{position + 1}.jpg", alt),
        )


def seed_promotions(db) -> None:
    for code, name, fee, percent, free_shipping in [
        ("basic", "Basic", 399, 5, 0),
        ("plus", "Plus", 799, 10, 1),
    ]:
        db.execute(
            "INSERT INTO membership_plans (code, name, monthly_fee_cents, discount_percent, "
            "free_shipping) VALUES (?, ?, ?, ?, ?) ON CONFLICT(code) DO UPDATE SET "
            "name = excluded.name, monthly_fee_cents = excluded.monthly_fee_cents, "
            "discount_percent = excluded.discount_percent, free_shipping = excluded.free_shipping",
            (code, name, fee, percent, free_shipping),
        )
    # value is a percent for 'percent' coupons and whole currency units for 'fixed' ones.
    for code, kind, value, minimum, members_only, until, limit in [
        ("WELCOME10", "percent", 10, 0, 0, FAR_FUTURE, None),
        ("PLUS15", "percent", 15, 0, 1, FAR_FUTURE, None),
        ("BIG20", "fixed", 20, 10000, 0, FAR_FUTURE, 500),
        ("EXPIRED5", "fixed", 5, 0, 0, "2026-01-31T00:00:00", None),
    ]:
        db.execute(
            "INSERT INTO coupons (code, kind, value, min_subtotal_cents, members_only, valid_from, "
            "valid_until, max_redemptions) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(code) DO "
            "UPDATE SET kind = excluded.kind, value = excluded.value, "
            "min_subtotal_cents = excluded.min_subtotal_cents, "
            "members_only = excluded.members_only, valid_until = excluded.valid_until, "
            "max_redemptions = excluded.max_redemptions",
            (code, kind, value, minimum, members_only, EPOCH, until, limit),
        )
    for version, days, fee, active, summary in [
        (1, 14, 0, 0, "Unused items can be returned within 14 days of delivery."),
        (2, 30, 10, 1, "Return within 30 days of delivery; a 10% restocking fee applies."),
    ]:
        db.execute(
            "INSERT INTO return_policies VALUES (?, ?, ?, ?, ?) ON CONFLICT(version) DO UPDATE SET "
            "window_days = excluded.window_days, restocking_fee_percent = excluded.restocking_fee_percent, "
            "is_active = excluded.is_active, summary = excluded.summary",
            (version, days, fee, active, summary),
        )


def seed_user(db, email, name, role, plan_code, password) -> None:
    row = db.execute("SELECT id FROM users WHERE email = ?", (email,)).fetchone()
    if row is None:
        user_id = accounts.create_user(db, email, name, password, role)
    else:
        user_id = row[0]
        accounts.set_password(db, user_id, password)
        db.execute("UPDATE users SET name = ?, role = ? WHERE id = ?", (name, role, user_id))
    if db.execute("SELECT 1 FROM addresses WHERE user_id = ?", (user_id,)).fetchone() is None:
        accounts.add_address(
            db, user_id, "Home", f"{name} Example", "1 Example Street", "Bilbao", "48001"
        )
    if plan_code:
        plan = db.execute("SELECT id FROM membership_plans WHERE code = ?", (plan_code,)).fetchone()
        db.execute(
            "INSERT INTO memberships VALUES (?, ?, ?, 'SEED') ON CONFLICT(user_id) DO UPDATE SET "
            "plan_id = excluded.plan_id, expires_at = excluded.expires_at",
            (user_id, plan[0], FAR_FUTURE),
        )


def seed_sample_order(db) -> str:
    """A delivered order so a return can be tried at once; the fixed key makes it idempotent."""
    alice = db.execute(
        "SELECT id FROM users WHERE email = ?", ("alice@storefront.example",)
    ).fetchone()[0]
    existing = db.execute(
        "SELECT number FROM orders WHERE user_id = ? AND idempotency_key = 'seed-order-1'", (alice,)
    ).fetchone()
    if existing:
        return existing["number"]
    cart = UserCart(db, alice)
    for slug in ("dot-grid-notebook", "enamel-mug"):
        cart.set(db.execute("SELECT id FROM products WHERE slug = ?", (slug,)).fetchone()[0], 2)
    address = db.execute("SELECT id FROM addresses WHERE user_id = ?", (alice,)).fetchone()[0]
    order_id, _ = place_order(db, alice, address, TEST_CARD, "seed-order-1")
    with transaction():
        for status in (shipping.PACKED, shipping.IN_TRANSIT, shipping.DELIVERED):
            shipping.advance_shipment(db, order_id, status, "Seed data", clock.now())
    return db.execute("SELECT number FROM orders WHERE id = ?", (order_id,)).fetchone()[0]
