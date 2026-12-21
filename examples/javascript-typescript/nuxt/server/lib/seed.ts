import { randomInt } from "node:crypto";
import type { Db } from "./db.ts";
import { transaction } from "./db.ts";
import { addAddress, getUser, registerUser } from "./accounts.ts";
import type { Role } from "./accounts.ts";
import { createPolicy } from "./admin.ts";
import { addToCart, cartFor } from "./cart.ts";
import { restock } from "./inventory.ts";
import { advanceShipment, checkout } from "./orders.ts";

export const SEED_CLOCK = new Date("2026-12-01T10:00:00.000Z");

// [name, price in cents, stock, members only]
const CATALOG: Record<string, [string, [string, number, number, boolean][]]> = {
  stationery: [
    "Stationery",
    [
      ["Dot Grid Notebook", 1250, 40, false],
      ["Fountain Pen", 4800, 8, false],
      ["Archival Ink Set", 2200, 0, false],
      ["Brass Pencil Case", 1800, 15, false],
    ],
  ],
  kitchen: [
    "Kitchen",
    [
      ["Enamel Mug", 1400, 30, false],
      ["Pour-over Kettle", 3900, 6, false],
      ["Walnut Cutting Board", 5500, 4, true],
      ["Linen Tea Towel", 950, 25, false],
    ],
  ],
  outdoors: [
    "Outdoors",
    [
      ["Compact Tent", 18900, 3, false],
      ["Trail Water Bottle", 2100, 50, false],
      ["Field Binoculars", 12900, 5, true],
      ["Wool Beanie", 2400, 0, false],
    ],
  ],
};

// Alt text and credit per bundled photo (public/photos/CREDITS.md); products
// without photos show the placeholder.
const PHOTOS: Record<string, [string, string][]> = {
  "archival-ink-set": [
    ["Old scratched glass inkwell", "W.carter, public domain"],
    ["Ornate metal inkwell", "Eric Polk, CC BY-SA 4.0"],
  ],
  "brass-pencil-case": [
    ["Two school pencil cases", "ABX, CC BY-SA 4.0"],
    ["Open pencil case with pens", "BilalSnackPack, CC BY-SA 4.0"],
  ],
  "compact-tent": [
    ["Dome tent by a lake", "ModalPeak, CC BY-SA 4.0"],
    ["Tent on a mountain trail", "Trougnouf (Benoit Brummer), CC BY 4.0"],
  ],
  "dot-grid-notebook": [
    ["Spiral notebook binding", "Dietmar Rabich, CC BY-SA 4.0"],
    ["Hand writing in a notebook", "Jairus Monilla, public domain"],
  ],
  "enamel-mug": [
    ["Decorated enamel mug", "Joostik, CC0"],
    ["Plain enamel mug", "knoe, CC BY 3.0"],
  ],
  "field-binoculars": [
    [
      "Navy binoculars",
      "U.S. Navy photo by Airman Ricardo J. Reyes, public domain",
    ],
    ["Compact 8x30 binoculars", "Jacek Halicki, CC BY-SA 4.0"],
  ],
  "fountain-pen": [
    ["Two-tone fountain pen nib", "ElooKoN, CC BY-SA 4.0"],
    ["Fountain pen writing on paper", "Petar Milošević, CC BY-SA 4.0"],
  ],
  "pour-over-kettle": [
    ["Cast iron tea kettle", "Steece, public domain"],
    ["Pour-over coffee setup with a kettle", "Cerebral726, CC BY-SA 4.0"],
  ],
  "trail-water-bottle": [
    ["Several reusable water bottles", "Worlds Direction, CC0"],
  ],
  "walnut-cutting-board": [
    ["Wooden cutting board", "Fructibus, CC0"],
    ["Chopping onion on a wooden board", "Sarah5252, CC BY-SA 4.0"],
  ],
  "wool-beanie": [
    ["Knit cap and loop scarf", "Tobias ToMar Maier, CC BY-SA 4.0"],
    ["Knit cap and neck warmer", "Tobias ToMar Maier, CC BY-SA 4.0"],
  ],
};

export const SEED_USERS: [string, string, Role, string | null][] = [
  ["customer@example.test", "Ana Customer", "customer", null],
  ["member@example.test", "Mo Member", "customer", "plus"],
  ["support@example.test", "Sam Support", "support", null],
  ["manager@example.test", "Mia Manager", "manager", null],
];

export function slugify(name: string): string {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

// Seeds an empty, migrated database. Returns the password used per email.
export function seedStore(
  db: Db,
  password = "",
  clock = SEED_CLOCK,
): Record<string, string> {
  if (db.prepare("SELECT 1 FROM products LIMIT 1").get())
    throw new Error("The database is already seeded; reset it first");
  const passwords: Record<string, string> = {};
  transaction(db, () => {
    const plan = db.prepare(
      `INSERT INTO plans (code, name, monthly_fee_cents, discount_percent, free_shipping)
        VALUES (?, ?, ?, ?, ?)`,
    );
    plan.run("basic", "Basic", 399, 5, 0);
    plan.run("plus", "Plus", 899, 10, 1);
    for (const [slug, [categoryName, items]] of Object.entries(CATALOG)) {
      const categoryId = Number(
        db
          .prepare("INSERT INTO categories (slug, name) VALUES (?, ?)")
          .run(slug, categoryName).lastInsertRowid,
      );
      for (const [name, price, stock, membersOnly] of items) {
        const productSlug = slugify(name);
        const id = Number(
          db
            .prepare(
              `INSERT
                  INTO products (slug, category_id, name, description,
                  price_cents, members_only)
                VALUES (?, ?, ?, ?, ?, ?)`,
            )
            .run(
              productSlug,
              categoryId,
              name,
              `${name}, part of our ${categoryName.toLowerCase()} range.`,
              price,
              membersOnly ? 1 : 0,
            ).lastInsertRowid,
        );
        if (stock) restock(db, id, stock, clock);
        (PHOTOS[productSlug] ?? []).forEach(([alt, credit], index) => {
          db.prepare(
            `INSERT INTO product_images (product_id, position, path, alt_text, credit)
              VALUES (?, ?, ?, ?, ?)`,
          ).run(
            id,
            index + 1,
            `/photos/${productSlug}-${index + 1}.jpg`,
            alt,
            credit,
          );
        });
      }
    }
    const coupon = db.prepare(`INSERT
          INTO coupons (code, kind, value, min_subtotal_cents, members_only,
          valid_from, valid_until, usage_limit)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?)`);
    coupon.run(
      "WELCOME10",
      "percent",
      10,
      0,
      0,
      "2026-01-01T00:00:00.000Z",
      "2099-12-31T23:59:59.000Z",
      null,
    );
    coupon.run(
      "PLUS15",
      "percent",
      15,
      0,
      1,
      "2026-01-01T00:00:00.000Z",
      "2099-12-31T23:59:59.000Z",
      null,
    );
    coupon.run(
      "FIVEOFF",
      "fixed",
      500,
      4000,
      0,
      "2026-01-01T00:00:00.000Z",
      "2099-12-31T23:59:59.000Z",
      2,
    );
    coupon.run(
      "SPRING25",
      "percent",
      20,
      0,
      0,
      "2025-03-01T00:00:00.000Z",
      "2025-05-31T23:59:59.000Z",
      null,
    );
    createPolicy(db, {
      window_days: 14,
      restocking_fee_percent: 0,
      summary: "Return within 14 days of delivery at no cost.",
    });
    createPolicy(
      db,
      {
        window_days: 30,
        restocking_fee_percent: 10,
        summary:
          "Return within 30 days of delivery; a 10% restocking fee applies.",
      },
      true,
    );
    for (const [email, name, role, planCode] of SEED_USERS) {
      passwords[email] =
        password || Array.from({ length: 10 }, () => randomInt(10)).join("");
      const user = registerUser(
        db,
        { email, name, password: passwords[email] },
        role,
      );
      if (planCode)
        db.prepare("UPDATE users SET plan_code = ? WHERE id = ?").run(
          planCode,
          user.id,
        );
    }
    const customer = getUser(db, 1);
    addAddress(db, customer.id, {
      line1: "Calle Mayor 1",
      city: "Bilbao",
      postal_code: "48001",
      country: "ES",
    });
    const cartId = cartFor(db, { userId: customer.id }, true) as number;
    addToCart(db, cartId, 1, 1, customer);
    addToCart(db, cartId, 5, 2, customer);
    const manager = getUser(db, 4);
    const order = checkout(
      db,
      customer,
      { idempotencyKey: "seed-order-1", card: "4242424242424242" },
      clock,
    );
    for (const [step, day] of [
      ["packed", 2],
      ["in_transit", 3],
      ["delivered", 4],
    ] as const) {
      advanceShipment(
        db,
        manager,
        order.id,
        step,
        new Date(Date.UTC(2026, 11, day, 12)),
      );
    }
  });
  return passwords;
}
