import { randomBytes } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
import { dirname } from "node:path";
import { all, iso, one, run, transaction, type Database } from "./db.ts";
import {
  advanceShipment,
  createUser,
  hashPassword,
  openDatabase,
  placeOrder,
  saveAddress,
  setQuantity,
  TEST_CARD,
  type Role,
  type User,
} from "./services.ts";

// Read by the command at the bottom; `photoCredits` shadows it with its own `path` parameter.
const path = process.env.STORE_DB ?? "data/store.sqlite3";
const EPOCH = new Date("2026-01-01T00:00:00Z");
const FAR_FUTURE = new Date("2030-01-01T00:00:00Z");
const CATALOG: Record<string, [string, number, number, boolean][]> = {
  Stationery: [
    ["Dot Grid Notebook", 550, 40, false],
    ["Fountain Pen", 2800, 12, false],
    ["Brass Pencil Case", 1990, 0, false],
    ["Archival Ink Set", 3400, 6, true],
  ],
  Kitchen: [
    ["Enamel Mug", 1200, 30, false],
    ["Pour-over Kettle", 4850, 8, false],
    ["Walnut Cutting Board", 3900, 5, false],
    ["Copper Saucepan", 12900, 3, true],
  ],
  Outdoors: [
    ["Trail Water Bottle", 1600, 25, false],
    ["Wool Beanie", 2200, 18, false],
    ["Compact Tent", 18900, 2, false],
    ["Field Binoculars", 9500, 4, false],
  ],
};
// Alt text per bundled photo, in gallery order; products without photos get the placeholder.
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
const USERS: [string, string, Role, string | null][] = [
  ["maria.manager", "Maria", "manager", null],
  ["sam.support", "Sam", "support", null],
  ["alice", "Alice", "customer", null],
  ["bruno", "Bruno", "customer", "plus"],
];

/**
 * Credits come from public/photos/CREDITS.md, so the page shows exactly what the license file
 * records.
 */
export function photoCredits(
  path = new URL("../public/photos/CREDITS.md", import.meta.url),
): Map<string, string> {
  const credits = new Map<string, string>();
  for (const line of readFileSync(path, "utf8").split("\n")) {
    const cells = line.split("|").map((cell) => cell.trim());
    const file = cells[1]?.match(/^`(.+\.jpg)`$/)?.[1];
    if (file)
      credits.set(
        file,
        `${cells[3]}, ${cells[4].replace(/\[(.+?)\]\(.+?\)/, "$1")}, via Wikimedia Commons`,
      );
  }
  return credits;
}

/** Idempotent: rerunning refreshes the same rows and keeps existing orders. */
export function seed(
  db: Database,
  password: string,
): { users: string[]; order: string } {
  const credits = photoCredits();
  transaction(db, () => {
    for (const [category, items] of Object.entries(CATALOG)) {
      db.prepare(
        `
          INSERT INTO categories (slug, name)
          VALUES (?, ?)
          ON CONFLICT (slug) DO UPDATE
          SET
        ` + "name = excluded.name",
      ).run(category.toLowerCase(), category);
      const categoryId = one(
        db,
        "SELECT id FROM categories WHERE slug = ?",
        category.toLowerCase(),
      )!.id;
      for (const [name, price, stock, membersOnly] of items) {
        const slug = name.toLowerCase().replaceAll(" ", "-");
        db.prepare(
          `
            INSERT INTO products (
              slug, category_id, name, description, price_cents, stock, members_only
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT (slug) DO UPDATE
            SET category_id = excluded.category_id,
              name = excluded.name,
              description = excluded.description,
              price_cents = excluded.price_cents,
              members_only = excluded.members_only
          `,
        ).run(
          slug,
          categoryId,
          name,
          `${name}, part of our ${category.toLowerCase()} range.`,
          price,
          stock,
          membersOnly ? 1 : 0,
        );
        const productId = one(
          db,
          "SELECT id FROM products WHERE slug = ?",
          slug,
        )!.id;
        db.prepare("DELETE FROM product_images WHERE product_id = ?").run(
          productId,
        );
        (PHOTOS[slug] ?? []).forEach((alt, position) => {
          const file = `${slug}-${position + 1}.jpg`;
          run(
            db,
            `
              INSERT INTO product_images (product_id, position, path, alt, credit)
              VALUES (?, ?,
            ` + "?, ?, ?)",
            productId,
            position,
            `/photos/${file}`,
            alt,
            credits.get(file) ?? "Credit missing",
          );
        });
      }
    }
    for (const [code, name, fee, percent, free] of [
      ["basic", "Basic", 399, 5, 0],
      ["plus", "Plus", 799, 10, 1],
    ] as const) {
      db.prepare(
        `
          INSERT OR REPLACE INTO plans (code, name, fee_cents, discount_percent, free_shipping)
          VALUES (?, ?, ?, ?, ?)
        `,
      ).run(code, name, fee, percent, free);
    }
    for (const [code, kind, value, minimum, membersOnly, until, limit] of [
      ["WELCOME10", "percent", 10, 0, 0, FAR_FUTURE, null],
      ["PLUS15", "percent", 15, 0, 1, FAR_FUTURE, null],
      ["BIG20", "fixed", 20, 10000, 0, FAR_FUTURE, 100],
      ["EXPIRED5", "fixed", 5, 0, 0, new Date("2026-01-31T00:00:00Z"), null],
    ] as const) {
      db.prepare(
        `
          INSERT INTO coupons (
            code, kind, value, min_subtotal_cents, members_only, valid_from, valid_until,
            usage_limit
          )
          VALUES (?, ?, ?, ?, ?, ?, ?, ?)
          ON CONFLICT (code) DO UPDATE
          SET kind = excluded.kind,
            value = excluded.value,
            min_subtotal_cents = excluded.min_subtotal_cents,
            members_only = excluded.members_only,
            valid_from = excluded.valid_from,
            valid_until = excluded.valid_until,
            usage_limit = excluded.usage_limit
        `,
      ).run(
        code,
        kind,
        value,
        minimum,
        membersOnly,
        iso(EPOCH),
        iso(until),
        limit,
      );
    }
    db.prepare(
      `
        INSERT OR REPLACE INTO return_policies
        VALUES (1, 14, 0, 0, 'Unused items can be returned within 14 days of delivery.'),
          (2, 30, 10, 1, 'Return within 30 days of delivery; a 10% restocking fee applies.')
      `,
    ).run();
  });
  const users = Object.fromEntries(
    USERS.map(([name, first, role, plan]) => [
      name,
      seedUser(db, name, first, role, password, plan),
    ]),
  );
  return { users: Object.keys(users), order: seedSampleOrder(db, users.alice) };
}

function seedUser(
  db: Database,
  username: string,
  firstName: string,
  role: Role,
  password: string,
  plan: string | null,
): User {
  const email = `${username}@storefront.example`;
  const existing = one(db, "SELECT id FROM users WHERE email = ?", email);
  const user: User = existing
    ? { id: existing.id, email, name: firstName, role }
    : createUser(db, email, firstName, password, role);
  db.prepare(
    "UPDATE users SET name = ?, role = ?, password_hash = ? WHERE id = ?",
  ).run(firstName, role, hashPassword(password), user.id);
  if (plan) {
    db.prepare(
      `
        INSERT OR REPLACE INTO memberships (
          user_id, plan_code, started_at, expires_at, payment_reference
        )
        VALUES (?, ?, ?, ?, 'SEED')
      `,
    ).run(user.id, plan, iso(EPOCH), iso(FAR_FUTURE));
  }
  if (!all(db, "SELECT 1 FROM addresses WHERE user_id = ?", user.id).length) {
    saveAddress(db, user, {
      label: "Home",
      fullName: `${firstName} Example`,
      line1: "1 Example Street",
      city: "Bilbao",
      postalCode: "48001",
      country: "ES",
      isDefault: true,
    });
  }
  return user;
}

/** A delivered order so returns can be tried right away; the fixed key makes reruns return it. */
function seedSampleOrder(db: Database, user: User): string {
  const existing = one(
    db,
    `
      SELECT number
      FROM orders
      WHERE user_id = ? AND idempotency_key = 'seed-order-1'
    `,
    user.id,
  );
  if (existing) return existing.number;
  setQuantity(db, { user }, "dot-grid-notebook", 2);
  setQuantity(db, { user }, "enamel-mug", 2);
  const address = one(
    db,
    "SELECT id FROM addresses WHERE user_id = ? AND is_default = 1",
    user.id,
  )!;
  const { order } = placeOrder(db, user, {
    addressId: address.id,
    cardNumber: TEST_CARD,
    idempotencyKey: "seed-order-1",
  });
  const staff: User = { ...user, role: "manager" };
  for (const status of ["packed", "in_transit", "delivered"] as const)
    advanceShipment(db, staff, order.number, status, "Seed data");
  return order.number;
}

if (import.meta.main) {
  const password =
    process.argv[2] ??
    process.env.STORE_DEMO_PASSWORD ??
    randomBytes(9).toString("base64url");
  mkdirSync(dirname(path), { recursive: true });
  const result = seed(openDatabase(path), password);
  console.log(
    `Seeded ${path}: users ${result.users.join(", ")} ` +
      `(emails end in @storefront.example), order ${result.order}.`,
  );
  if (!process.argv[2] && !process.env.STORE_DEMO_PASSWORD)
    console.log(`Generated demo password (shown once): ${password}`);
}
