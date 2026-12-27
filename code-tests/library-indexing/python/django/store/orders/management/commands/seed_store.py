"""Load deterministic fictional data. Safe to run repeatedly."""

import os
import secrets
from datetime import (
    datetime,
    timedelta,
)
from datetime import timezone as dt_timezone
from decimal import Decimal

from django.contrib.auth.models import (
    Permission,
    User,
)
from django.core.management.base import BaseCommand
from django.db import transaction

from accounts.models import (
    Address,
    Role,
)
from orders.models import (
    Order,
    ReturnPolicy,
    Shipment,
)
from orders.workflows import (
    CheckoutRequest,
    add_item,
    advance_shipment,
    get_cart,
    place_order,
)
from products.models import (
    Category,
    Product,
    ProductImage,
)
from promotions.models import (
    Coupon,
    Membership,
    MembershipPlan,
)

EPOCH = datetime(2026, 1, 1, tzinfo=dt_timezone.utc)
FAR_FUTURE = datetime(2030, 1, 1, tzinfo=dt_timezone.utc)
TEST_CARD = "4242 4242 4242 4242"

CATALOG = {
    ("Stationery", "stationery"): [
        ("Dot Grid Notebook", "5.50", 40, False),
        ("Fountain Pen", "28.00", 12, False),
        ("Brass Pencil Case", "19.90", 0, False),
        ("Archival Ink Set", "34.00", 6, True),
    ],
    ("Kitchen", "kitchen"): [
        ("Enamel Mug", "12.00", 30, False),
        ("Pour-over Kettle", "48.50", 8, False),
        ("Walnut Cutting Board", "39.00", 5, False),
        ("Copper Saucepan", "129.00", 3, True),
    ],
    ("Outdoors", "outdoors"): [
        ("Trail Water Bottle", "16.00", 25, False),
        ("Wool Beanie", "22.00", 18, False),
        ("Compact Tent", "189.00", 2, False),
        ("Field Binoculars", "95.00", 4, False),
    ],
}
# Alt text per bundled photo, in gallery order. Products without photos use the placeholder.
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
    # username, first name, role, membership plan code
    ("maria.manager", "Maria", Role.MANAGER, None),
    ("sam.support", "Sam", Role.SUPPORT, None),
    ("alice", "Alice", Role.CUSTOMER, None),
    ("bruno", "Bruno", Role.CUSTOMER, "plus"),
]


class Command(BaseCommand):
    help = (
        "Create or refresh the storefront's fictional catalog, users, coupons and a sample order."
    )

    def add_arguments(self, parser) -> None:
        parser.add_argument(
            "--password",
            help="Password for every demo user (else STORE_DEMO_PASSWORD, "
            "else a random one that is printed once).",
        )

    def handle(self, *args, password: str | None = None, **options) -> None:
        password = password or os.environ.get("STORE_DEMO_PASSWORD") or secrets.token_urlsafe(12)
        with transaction.atomic():
            products = seed_catalog()
            plans = seed_promotions()
            users = {name: seed_user(name, first, role, password) for name, first, role, _ in USERS}
            for name, _, _, plan_code in USERS:
                if plan_code:
                    Membership.objects.update_or_create(
                        user=users[name],
                        defaults={
                            "plan": plans[plan_code],
                            "started_at": EPOCH,
                            "expires_at": FAR_FUTURE,
                            "payment_reference": "SEED",
                        },
                    )
        order = seed_sample_order(
            users["alice"], products["dot-grid-notebook"], products["enamel-mug"]
        )
        self.stdout.write(
            self.style.SUCCESS(
                f"Seeded {len(products)} products, {len(users)} users and order {order.number}."
            )
        )
        self.stdout.write(f"Demo users: {', '.join(users)}. Password: {password}")


def seed_catalog() -> dict[str, Product]:
    products = {}
    for (category_name, category_slug), items in CATALOG.items():
        category, _ = Category.objects.update_or_create(
            slug=category_slug, defaults={"name": category_name}
        )
        for name, price, stock, members_only in items:
            slug = name.lower().replace(" ", "-")
            products[slug], _ = Product.objects.update_or_create(
                slug=slug,
                defaults={
                    "category": category,
                    "name": name,
                    "price": Decimal(price),
                    "stock": stock,
                    "members_only": members_only,
                    "description": f"{name}, part of our {category_name.lower()} range.",
                },
            )
            seed_photos(products[slug])
    return products


def seed_photos(product: Product) -> None:
    """Attach the bundled photos (see products/static/products/img/photos/CREDITS.md)."""
    paths = []
    for position, alt_text in enumerate(PHOTOS.get(product.slug, [])):
        paths.append(f"products/img/photos/{product.slug}-{position + 1}.jpg")
        ProductImage.objects.update_or_create(
            product=product,
            position=position,
            defaults={"static_path": paths[-1], "alt_text": alt_text},
        )
    product.images.exclude(static_path__in=paths).delete()


def seed_promotions() -> dict[str, MembershipPlan]:
    plans = {}
    for code, name, fee, percent, free_shipping in [
        ("basic", "Basic", "3.99", 5, False),
        ("plus", "Plus", "7.99", 10, True),
    ]:
        plans[code], _ = MembershipPlan.objects.update_or_create(
            code=code,
            defaults={
                "name": name,
                "monthly_fee": Decimal(fee),
                "discount_percent": percent,
                "free_shipping": free_shipping,
            },
        )
    coupons = [
        ("WELCOME10", "percent", "10", "0", False, FAR_FUTURE),
        ("PLUS15", "percent", "15", "0", True, FAR_FUTURE),
        ("BIG20", "fixed", "20", "100", False, FAR_FUTURE),
        ("EXPIRED5", "fixed", "5", "0", False, EPOCH + timedelta(days=30)),
    ]
    for code, kind, value, minimum, members_only, until in coupons:
        Coupon.objects.update_or_create(
            code=code,
            defaults={
                "kind": kind,
                "value": Decimal(value),
                "min_subtotal": Decimal(minimum),
                "members_only": members_only,
                "valid_from": EPOCH,
                "valid_until": until,
            },
        )
    ReturnPolicy.objects.update_or_create(
        version=1,
        defaults={
            "window_days": 14,
            "restocking_fee_percent": 0,
            "is_active": False,
            "summary": "Unused items can be returned within 14 days of delivery.",
        },
    )
    ReturnPolicy.objects.update_or_create(
        version=2,
        defaults={
            "window_days": 30,
            "restocking_fee_percent": 10,
            "is_active": True,
            "summary": "Return within 30 days of delivery; a 10% restocking fee applies.",
        },
    )
    return plans


def seed_user(username: str, first_name: str, role: str, password: str) -> User:
    user, _ = User.objects.update_or_create(
        username=username,
        defaults={
            "first_name": first_name,
            "email": f"{username}@storefront.example",
            "is_staff": role != Role.CUSTOMER,
            "is_superuser": role == Role.MANAGER,
        },
    )
    user.set_password(password)
    user.save()
    user.profile.role = role
    user.profile.save()
    if role == Role.SUPPORT:
        user.user_permissions.set(
            Permission.objects.filter(
                content_type__app_label="orders", codename__regex=r"^(view|change)_"
            )
        )
    Address.objects.update_or_create(
        user=user,
        label="Home",
        defaults={
            "full_name": f"{first_name} Example",
            "line1": "1 Example Street",
            "city": "Bilbao",
            "postal_code": "48001",
            "country": "ES",
            "is_default": True,
        },
    )
    return user


def seed_sample_order(user: User, *products: Product) -> Order:
    """A delivered order so returns can be tried right away; the fixed key makes it idempotent."""
    existing = Order.objects.filter(user=user, idempotency_key="seed-order-1").first()
    if existing:
        return existing
    cart = get_cart(type("SeedRequest", (), {"user": user, "session": {}})())
    for product in products:
        add_item(cart, product, 2)
    order, _ = place_order(
        user,
        cart,
        CheckoutRequest(
            address=user.addresses.get(is_default=True),
            card_number=TEST_CARD,
            idempotency_key="seed-order-1",
        ),
    )
    for status in (Shipment.Status.PACKED, Shipment.Status.IN_TRANSIT, Shipment.Status.DELIVERED):
        advance_shipment(order.shipment, status, note="Seed data")
    return order
