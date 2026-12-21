use crate::db::{Db, StoreError, one, random_hex};
use crate::models::roles;
use crate::{accounts, cart, checkout, inventory, orders, rules};
use rusqlite::{Connection, params};

pub struct SeedItem {
    pub name: &'static str,
    pub price_cents: i64,
    pub stock: i64,
    pub members_only: bool,
}

const fn item(name: &'static str, price_cents: i64, stock: i64, members_only: bool) -> SeedItem {
    SeedItem {
        name,
        price_cents,
        stock,
        members_only,
    }
}

pub const ITEMS: &[(&str, [SeedItem; 4])] = &[
    (
        "Kitchen",
        [
            item("Enamel Mug", 1200, 30, false),
            item("Pour-over Kettle", 4850, 8, false),
            item("Walnut Cutting Board", 3900, 5, false),
            item("Copper Saucepan", 12900, 3, true),
        ],
    ),
    (
        "Outdoors",
        [
            item("Trail Water Bottle", 1600, 25, false),
            item("Wool Beanie", 2200, 18, false),
            item("Compact Tent", 18900, 2, false),
            item("Field Binoculars", 9500, 4, false),
        ],
    ),
    (
        "Stationery",
        [
            item("Dot Grid Notebook", 550, 40, false),
            item("Fountain Pen", 2800, 12, false),
            item("Brass Pencil Case", 1990, 0, false),
            item("Archival Ink Set", 3400, 6, true),
        ],
    ),
];

// Alt text per bundled photo in gallery order; credits are in static/img/photos/CREDITS.md.
const PHOTOS: &[(&str, &[&str])] = &[
    (
        "dot-grid-notebook",
        &[
            "Close-up of a spiral notebook binding",
            "Hand writing in an open notebook",
        ],
    ),
    (
        "fountain-pen",
        &[
            "Close-up of a two-tone fountain pen nib",
            "Fountain pen writing on paper",
        ],
    ),
    (
        "brass-pencil-case",
        &[
            "Assorted school pencil cases",
            "Pencil case filled with pencils",
        ],
    ),
    (
        "archival-ink-set",
        &["Old glass inkwell", "Decorative metal inkwell"],
    ),
    ("enamel-mug", &["White enamel mug", "Enamel mug on a table"]),
    (
        "pour-over-kettle",
        &[
            "Cast iron tea kettle",
            "Pour-over coffee setup with a kettle",
        ],
    ),
    (
        "walnut-cutting-board",
        &[
            "Wooden cutting board",
            "Chopping onions on a wooden cutting board",
        ],
    ),
    ("trail-water-bottle", &["Several reusable water bottles"]),
    (
        "wool-beanie",
        &[
            "Knit cap with a matching loop scarf",
            "Knit cap with a neck warmer",
        ],
    ),
    (
        "compact-tent",
        &[
            "Dome tent at a lakeside campsite",
            "Tent pitched beside a mountain trail",
        ],
    ),
    (
        "field-binoculars",
        &["Pair of binoculars", "Compact 8x30 binoculars"],
    ),
];

pub fn slug(name: &str) -> String {
    name.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
}

/// Deterministic fictional data; safe to run repeatedly. Also resets the demo passwords. Returns the password in use.
pub fn run(db: &Db, password: Option<&str>) -> Result<String, StoreError> {
    let effective = match password.filter(|p| !p.is_empty()) {
        Some(p) => p.to_string(),
        None => db.with(generate)?,
    };
    if !rules::is_valid_password(&effective) {
        return Err(StoreError::field(rules::PASSWORD_RULE, "password"));
    }
    db.tx(|conn| {
        catalog(conn)?;
        promotions(conn)?;
        user(
            conn,
            roles::MANAGER,
            "maria.manager@storefront.example",
            "Maria",
            None,
            &effective,
        )?;
        user(
            conn,
            roles::SUPPORT,
            "sam.support@storefront.example",
            "Sam",
            None,
            &effective,
        )?;
        user(
            conn,
            roles::CUSTOMER,
            "alice@storefront.example",
            "Alice",
            None,
            &effective,
        )?;
        user(
            conn,
            roles::CUSTOMER,
            "bruno@storefront.example",
            "Bruno",
            Some("plus"),
            &effective,
        )?;
        Ok(())
    })?;
    db.tx(sample_order)?;
    Ok(effective)
}

fn generate(conn: &Connection) -> Result<String, StoreError> {
    let hex = random_hex(conn, 12)?;
    Ok(hex.bytes().map(|b| char::from(b'0' + b % 10)).collect())
}

fn catalog(conn: &Connection) -> Result<(), StoreError> {
    for (category, items) in ITEMS {
        let category_slug = slug(category);
        conn.execute("INSERT INTO categories (name, slug) VALUES (?1, ?2) ON CONFLICT (slug) DO UPDATE SET name = excluded.name", params![category, category_slug])?;
        let category_id: i64 = conn.query_row(
            "SELECT id FROM categories WHERE slug = ?",
            [&category_slug],
            |r| r.get(0),
        )?;
        for item in items {
            let product_slug = slug(item.name);
            let created = one(
                conn,
                "SELECT 1 FROM products WHERE slug = ?",
                [&product_slug],
                |_| Ok(()),
            )?
            .is_none();
            conn.execute(
                "INSERT INTO products (category_id, name, slug, description, short_description, price_cents, stock, members_only) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)
                 ON CONFLICT (slug) DO UPDATE SET category_id = excluded.category_id, name = excluded.name, description = excluded.description,
                 short_description = excluded.short_description, price_cents = excluded.price_cents, members_only = excluded.members_only",
                params![category_id, item.name, product_slug, format!("{}, part of our {} range.", item.name, category.to_lowercase()), format!("{} from the {} range.", item.name, category.to_lowercase()), item.price_cents, item.members_only],
            )?;
            let id: i64 = conn.query_row(
                "SELECT id FROM products WHERE slug = ?",
                [&product_slug],
                |r| r.get(0),
            )?;
            conn.execute("DELETE FROM product_images WHERE product_id = ?", [id])?;
            for (position, alt) in PHOTOS
                .iter()
                .find(|(s, _)| *s == product_slug)
                .map_or(&[][..], |(_, alts)| alts)
                .iter()
                .enumerate()
            {
                conn.execute("INSERT INTO product_images (product_id, position, path, alt_text) VALUES (?, ?, ?, ?)", params![id, position as i64, format!("/img/photos/{product_slug}-{}.jpg", position + 1), alt])?;
            }
            if created && item.stock > 0 {
                inventory::adjust(conn, id, item.stock, "restock", "seed")?;
            }
        }
    }
    Ok(())
}

fn promotions(conn: &Connection) -> Result<(), StoreError> {
    for (code, name, fee, percent, free) in [
        ("basic", "Basic", 399, 5, false),
        ("plus", "Plus", 799, 10, true),
    ] {
        conn.execute(
            "INSERT INTO plans (code, name, monthly_fee_cents, discount_percent, free_shipping) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (code) DO UPDATE SET name = excluded.name, monthly_fee_cents = excluded.monthly_fee_cents, discount_percent = excluded.discount_percent, free_shipping = excluded.free_shipping",
            params![code, name, fee, percent, free],
        )?;
    }
    // Value is a percent for percent coupons and whole currency units for fixed ones.
    for (code, kind, value, minimum, members, until, limit) in [
        (
            "WELCOME10",
            "percent",
            10,
            0,
            false,
            "2030-01-01T00:00:00Z",
            None,
        ),
        (
            "PLUS15",
            "percent",
            15,
            0,
            true,
            "2030-01-01T00:00:00Z",
            None,
        ),
        (
            "BIG20",
            "fixed",
            20,
            10_000,
            false,
            "2030-01-01T00:00:00Z",
            Some(500),
        ),
        (
            "EXPIRED5",
            "fixed",
            5,
            0,
            false,
            "2026-01-31T00:00:00Z",
            None,
        ),
    ] {
        conn.execute(
            "INSERT INTO coupons (code, kind, value, min_subtotal_cents, members_only, valid_from, valid_until, max_redemptions) VALUES (?1, ?2, ?3, ?4, ?5, '2026-01-01T00:00:00Z', ?6, ?7)
             ON CONFLICT (code) DO UPDATE SET kind = excluded.kind, value = excluded.value, min_subtotal_cents = excluded.min_subtotal_cents, members_only = excluded.members_only,
             valid_until = excluded.valid_until, max_redemptions = excluded.max_redemptions",
            params![code, kind, value, minimum, members, until, limit],
        )?;
    }
    for (version, days, fee, active, summary) in [
        (
            1,
            14,
            0,
            false,
            "Unused items can be returned within 14 days of delivery.",
        ),
        (
            2,
            30,
            10,
            true,
            "Return within 30 days of delivery; a 10% restocking fee applies.",
        ),
    ] {
        conn.execute(
            "INSERT INTO return_policies (version, window_days, restocking_fee_percent, active, summary) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (version) DO UPDATE SET window_days = excluded.window_days, restocking_fee_percent = excluded.restocking_fee_percent, active = excluded.active, summary = excluded.summary",
            params![version, days, fee, active, summary],
        )?;
    }
    Ok(())
}

fn user(
    conn: &Connection,
    role: &str,
    email: &str,
    name: &str,
    plan: Option<&str>,
    password: &str,
) -> Result<(), StoreError> {
    let existing = match accounts::find_by_email(conn, email)? {
        Some(user) => user,
        None => accounts::register(conn, name, email, password, role)?,
    };
    accounts::reset(conn, existing.id, role, password, plan)?;
    if accounts::addresses(conn, existing.id)?.is_empty() {
        accounts::add_address(conn, existing.id, "12 Harbour Street", "Portville", "40100")?;
    }
    Ok(())
}

/// One delivered order for Alice, so returns can be tried straight away.
fn sample_order(conn: &Connection) -> Result<(), StoreError> {
    let alice = accounts::find_by_email(conn, "alice@storefront.example")?.expect("seeded");
    if !orders::for_user(conn, alice.id)?.is_empty() {
        return Ok(());
    }
    let owner = cart::user_owner(alice.id);
    for (slug, quantity) in [("enamel-mug", 2), ("dot-grid-notebook", 1)] {
        let id: i64 = conn.query_row("SELECT id FROM products WHERE slug = ?", [slug], |r| {
            r.get(0)
        })?;
        cart::add(conn, &owner, Some(&alice), id, quantity)?;
    }
    let address = accounts::addresses(conn, alice.id)?[0].id;
    let order_id = place_in_tx(conn, &alice, address)?;
    for _ in 0..3 {
        orders::advance(conn, order_id)?;
    }
    Ok(())
}

fn place_in_tx(
    conn: &Connection,
    alice: &crate::models::User,
    address: i64,
) -> Result<i64, StoreError> {
    // The seeded order is already delivered: nothing is owed to its customer.
    let id = checkout::place_in(
        conn,
        alice,
        address,
        "4242 4242 4242 4242",
        "seed-sample-order",
        "",
    )?;
    crate::confirmation::clear(conn, id)?;
    Ok(id)
}
