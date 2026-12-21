import { randomBytes } from "node:crypto";
import { hashPassword } from "./accounts.ts";
import { insertId, transaction, type Database } from "./db.ts";
import { moveStock } from "./inventory.ts";
import { ShipmentFlow } from "./shipping.ts";

const EPOCH = "2026-01-01T00:00:00.000Z";
const FAR_FUTURE = "2030-01-01T00:00:00.000Z";
const CATALOG: [string, string, [string, number, number, boolean][]][] = [
  [
    "Stationery",
    "stationery",
    [
      ["Dot Grid Notebook", 550, 40, false],
      ["Fountain Pen", 2800, 12, false],
      ["Brass Pencil Case", 1990, 0, false],
      ["Archival Ink Set", 3400, 6, true],
    ],
  ],
  [
    "Kitchen",
    "kitchen",
    [
      ["Enamel Mug", 1200, 30, false],
      ["Pour-over Kettle", 4850, 8, false],
      ["Walnut Cutting Board", 3900, 5, false],
      ["Copper Saucepan", 12900, 3, true],
    ],
  ],
  [
    "Outdoors",
    "outdoors",
    [
      ["Trail Water Bottle", 1600, 25, false],
      ["Wool Beanie", 2200, 18, false],
      ["Compact Tent", 18900, 2, false],
      ["Field Binoculars", 9500, 4, false],
    ],
  ],
];
// Alt text per bundled photo in gallery order; see public/photos/CREDITS.md. Missing entries
// use the placeholder.
const PHOTOS: Record<string, string[]> = {
  "dot-grid-notebook": [
    "Close-up of a spiral notebook binding",
    "Hand writing in an open notebook",
  ],
  "fountain-pen": [
    "Close-up of a two-tone fountain pen nib",
    "Fountain pen writing on paper",
  ],
  "brass-pencil-case": [
    "Assorted school pencil cases",
    "Pencil case filled with pencils",
  ],
  "archival-ink-set": ["Old glass inkwell", "Decorative metal inkwell"],
  "enamel-mug": ["White enamel mug", "Enamel mug on a table"],
  "pour-over-kettle": [
    "Cast iron tea kettle",
    "Pour-over coffee setup with a kettle",
  ],
  "walnut-cutting-board": [
    "Wooden cutting board",
    "Chopping onions on a wooden cutting board",
  ],
  "trail-water-bottle": ["Several reusable water bottles"],
  "wool-beanie": [
    "Knit cap with a matching loop scarf",
    "Knit cap with a neck warmer",
  ],
  "compact-tent": [
    "Dome tent at a lakeside campsite",
    "Tent pitched beside a mountain trail",
  ],
  "field-binoculars": ["Pair of binoculars", "Compact 8x30 binoculars"],
};
export const DEMO_USERS: [
  string,
  string,
  "customer" | "support" | "manager",
  string | null,
][] = [
  ["maria.manager@example.test", "Maria", "manager", null],
  ["sam.support@example.test", "Sam", "support", null],
  ["alice@example.test", "Alice", "customer", null],
  ["bruno@example.test", "Bruno", "customer", "plus"],
];
const TABLES = [
  "outbox",
  "return_lines",
  "returns",
  "shipment_events",
  "coupon_redemptions",
  "order_lines",
  "orders",
  "cart_items",
  "carts",
  "memberships",
  "favorites",
  "stock_movements",
  "product_images",
  "products",
  "categories",
  "plans",
  "coupons",
  "return_policies",
  "addresses",
  "sessions",
  "users",
];

// Rebuilds the same fictional store every time. Returns the password so the caller can print a
// generated one.
export function seedStore(
  db: Database,
  password: string = process.env.STORE_DEMO_PASSWORD ??
    randomBytes(9).toString("base64url"),
  now: Date = new Date(),
): string {
  transaction(db, () => {
    for (const table of TABLES)
      db.exec(`
        DELETE FROM ${table}
      `);
    const plans = new Map<string, number>();
    for (const [code, name, price, percent, free] of [
      ["basic", "Basic", 399, 5, 0],
      ["plus", "Plus", 799, 10, 1],
    ] as const) {
      plans.set(
        code,
        insertId(
          db
            .prepare(
              `
                INSERT INTO plans (code, name, price_cents, discount_percent, free_shipping)
              ` + "VALUES (?, ?, ?, ?, ?)",
            )
            .run(code, name, price, percent, free),
        ),
      );
    }
    for (const [code, kind, amount, minimum, members, until] of [
      ["WELCOME10", "percent", 10, 0, 0, FAR_FUTURE],
      ["PLUS15", "percent", 15, 0, 1, FAR_FUTURE],
      ["BIG20", "fixed", 2000, 10000, 0, FAR_FUTURE],
      ["EXPIRED5", "fixed", 500, 0, 0, "2026-01-31T00:00:00.000Z"],
    ] as const) {
      db.prepare(
        `
          INSERT INTO coupons (
            code, kind, amount, starts_at, ends_at, min_subtotal_cents, members_only
          )
          VALUES (?, ?, ?, ?, ?, ?, ?)
        `,
      ).run(code, kind, amount, EPOCH, until, minimum, members);
    }
    db.prepare("INSERT INTO return_policies VALUES (1, 14, 0, 0, ?)").run(
      "Return within 14 days of delivery.",
    );
    db.prepare("INSERT INTO return_policies VALUES (2, 30, 10, 1, ?)").run(
      "Return within 30 days of delivery; a 10% restocking fee applies.",
    );
    const products = new Map<string, number>();
    for (const [categoryName, categorySlug, items] of CATALOG) {
      const categoryId = insertId(
        db
          .prepare("INSERT INTO categories (slug, name) VALUES (?, ?)")
          .run(categorySlug, categoryName),
      );
      for (const [name, price, stock, membersOnly] of items) {
        const slug = name.toLowerCase().replace(/ /g, "-");
        const id = insertId(
          db
            .prepare(
              `
                INSERT INTO products (
                  slug, category_id, name, description, price_cents, stock, members_only
                )
                VALUES (?, ?, ?, ?, ?, 0, ?)
              `,
            )
            .run(
              slug,
              categoryId,
              name,
              `${name}, part of our ${categoryName.toLowerCase()} range.`,
              price,
              Number(membersOnly),
            ),
        );
        (PHOTOS[slug] ?? []).forEach((alt, position) =>
          db
            .prepare(
              `
                INSERT INTO product_images (product_id, position, src, alt)
                VALUES (?, ?, ?, ?)
              `,
            )
            .run(id, position, `/photos/${slug}-${position + 1}.jpg`, alt),
        );
        if (stock) moveStock(db, id, stock, "restock", "seed", now);
        products.set(slug, id);
      }
    }
    const users = new Map<string, number>();
    for (const [email, name, role, plan] of DEMO_USERS) {
      const id = insertId(
        db
          .prepare(
            `
              INSERT INTO users (email, name, password_hash, role)
              VALUES (?, ?, ?, ?)
            `,
          )
          .run(email, name, hashPassword(password), role),
      );
      users.set(name, id);
      if (plan)
        db.prepare(
          `
            INSERT INTO memberships (user_id, plan_id, started_at, payment_ref)
            VALUES (?, ?, ?,
          ` + "'seed')",
        ).run(id, plans.get(plan)!, EPOCH);
      db.prepare(
        `
          INSERT INTO addresses (user_id, label, line1, city, postal_code, country, is_default)
          VALUES (?, 'Home', ?, 'Bilbao', '48001', 'ES', 1)
        `,
      ).run(id, `${10 + id} Fictional Street`);
    }
    // Alice's delivered sample order, inside the active policy's return window.
    const alice = users.get("Alice")!;
    const orderId = insertId(
      db
        .prepare(
          `
            INSERT INTO orders (
              user_id, status, address, subtotal_cents, discount_cents, shipping_cents,
              total_cents, policy_version, payment_ref, idempotency_key, created_at
            )
            VALUES (
              ?, 'pending', '11 Fictional Street, 48001 Bilbao, ES', 4050, 0, 495, 4545, 2,
              'seed', 'seed', ?
            )
          `,
        )
        .run(alice, now.toISOString()),
    );
    for (const [slug, price, quantity] of [
      ["enamel-mug", 1200, 2],
      ["dot-grid-notebook", 550, 3],
    ] as const) {
      db.prepare(
        `
          INSERT INTO order_lines (order_id, product_id, name, unit_price_cents, quantity)
        ` + "VALUES (?, ?, (SELECT name FROM products WHERE id = ?), ?, ?)",
      ).run(orderId, products.get(slug)!, products.get(slug)!, price, quantity);
      moveStock(
        db,
        products.get(slug)!,
        -quantity,
        "sale",
        `order ${orderId}`,
        now,
      );
    }
    const flow = new ShipmentFlow(db);
    for (const status of ["packed", "in_transit", "delivered"] as const)
      flow.move(orderId, status, "Seeded sample", now);
  });
  return password;
}
