import { randomInt } from "node:crypto";
import { passwordError } from "../shared/validation.js";
import { nowIso, transaction } from "./db.js";
import {
  advanceShipment,
  hashPassword,
  placeOrder,
  addToCart,
  saveAddress,
  getUser,
} from "./services.js";

const EPOCH = "2026-01-01T00:00:00.000Z";
const FAR_FUTURE = "2030-01-01T00:00:00.000Z";
export const TEST_CARD = "4242 4242 4242 4242";

const CATALOG = {
  "stationery:Stationery": [
    ["Dot Grid Notebook", 550, 40, false],
    ["Fountain Pen", 2800, 12, false],
    ["Brass Pencil Case", 1990, 0, false],
    ["Archival Ink Set", 3400, 6, true],
  ],
  "kitchen:Kitchen": [
    ["Enamel Mug", 1200, 30, false],
    ["Pour-over Kettle", 4850, 8, false],
    ["Walnut Cutting Board", 3900, 5, false],
    ["Copper Saucepan", 12900, 3, true],
  ],
  "outdoors:Outdoors": [
    ["Trail Water Bottle", 1600, 25, false],
    ["Wool Beanie", 2200, 18, false],
    ["Compact Tent", 18900, 2, false],
    ["Field Binoculars", 9500, 4, false],
  ],
};
// Alt text per bundled photo in gallery order (credits in public/photos/CREDITS.md); the copper
// saucepan has none.
const PHOTOS = {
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
const USERS = [
  ["maria.manager", "Maria", "manager", null],
  ["sam.support", "Sam", "support", null],
  ["alice", "Alice", "customer", null],
  ["bruno", "Bruno", "customer", "plus"],
];

/** Ten random digits; a string, so leading zeros are kept. */
function demoPassword() {
  return Array.from({ length: 10 }, () => String(randomInt(10))).join("");
}

/** Idempotent: rerunning refreshes the same rows. Returns the password used for every demo user. */
export function seed(
  db,
  password = process.env.STORE_DEMO_PASSWORD || demoPassword(),
) {
  // Demo users follow the same digits-only policy as sign-up, so the login form accepts them.
  const problem = passwordError(password);
  if (problem) throw new Error(`Demo password: ${problem}`);
  const users = transaction(db, () => {
    seedCatalog(db);
    seedPromotions(db);
    return Object.fromEntries(
      USERS.map(([name, first, role, plan]) => [
        name,
        seedUser(db, name, first, role, plan, password),
      ]),
    );
  });
  seedSampleOrder(db, users.alice, users["maria.manager"]);
  return { password, users };
}

function seedCatalog(db) {
  for (const [key, items] of Object.entries(CATALOG)) {
    const [slug, name] = key.split(":");
    db.prepare(
      `
        INSERT INTO categories (slug, name)
        VALUES (?, ?)
        ON CONFLICT (slug) DO UPDATE
        SET name
      ` + "= excluded.name",
    ).run(slug, name);
    const categoryId = db
      .prepare("SELECT id FROM categories WHERE slug = ?")
      .get(slug).id;
    for (const [title, price, stock, membersOnly] of items) {
      const productSlug = title.toLowerCase().replaceAll(" ", "-");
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
        productSlug,
        categoryId,
        title,
        `${title}, part of our ${name.toLowerCase()} range.`,
        price,
        stock,
        membersOnly ? 1 : 0,
      );
      const productId = db
        .prepare("SELECT id FROM products WHERE slug = ?")
        .get(productSlug).id;
      db.prepare("DELETE FROM product_images WHERE product_id = ?").run(
        productId,
      );
      (PHOTOS[productSlug] ?? []).forEach((alt, position) => {
        db.prepare(
          `
            INSERT INTO product_images (product_id, position, path, alt_text)
            VALUES (?, ?, ?, ?)
          `,
        ).run(
          productId,
          position,
          `/photos/${productSlug}-${position + 1}.jpg`,
          alt,
        );
      });
    }
  }
}

function seedPromotions(db) {
  for (const [code, name, fee, percent, free] of [
    ["basic", "Basic", 399, 5, 0],
    ["plus", "Plus", 799, 10, 1],
  ]) {
    db.prepare(
      `
        INSERT INTO plans (code, name, monthly_fee_cents, discount_percent, free_shipping)
        VALUES (?, ?, ?, ?, ?)
        ON CONFLICT (code) DO UPDATE
        SET name = excluded.name,
          monthly_fee_cents = excluded.monthly_fee_cents,
          discount_percent = excluded.discount_percent,
          free_shipping = excluded.free_shipping
      `,
    ).run(code, name, fee, percent, free);
  }
  const coupons = [
    ["WELCOME10", "percent", 10, 0, 0, FAR_FUTURE, null],
    ["PLUS15", "percent", 15, 0, 1, FAR_FUTURE, null],
    ["BIG20", "fixed", 20, 10000, 0, FAR_FUTURE, 100],
    ["EXPIRED5", "fixed", 5, 0, 0, "2026-01-31T00:00:00.000Z", null],
  ];
  for (const [
    code,
    kind,
    value,
    minimum,
    membersOnly,
    until,
    limit,
  ] of coupons) {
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
    ).run(code, kind, value, minimum, membersOnly, EPOCH, until, limit);
  }
  db.prepare("UPDATE return_policies SET is_active = 0").run();
  for (const [version, days, fee, active, summary] of [
    [1, 14, 0, 0, "Unused items can be returned within 14 days of delivery."],
    [
      2,
      30,
      10,
      1,
      "Return within 30 days of delivery; a 10% restocking fee applies.",
    ],
  ]) {
    db.prepare(
      `
        INSERT INTO return_policies (
          version, window_days, restocking_fee_percent, is_active, summary
        )
        VALUES (?, ?, ?, ?, ?)
        ON CONFLICT (version) DO UPDATE
        SET window_days = excluded.window_days,
          restocking_fee_percent = excluded.restocking_fee_percent,
          is_active = excluded.is_active,
          summary = excluded.summary
      `,
    ).run(version, days, fee, active, summary);
  }
}

function seedUser(db, username, firstName, role, planCode, password) {
  const email = `${username}@storefront.example`;
  db.prepare(
    `
      INSERT INTO users (email, name, password_hash, role, created_at)
      VALUES (?, ?, ?, ?, ?)
      ON CONFLICT (email) DO UPDATE
      SET name = excluded.name,
        password_hash = excluded.password_hash,
        role = excluded.role
    `,
  ).run(email, firstName, hashPassword(password), role, EPOCH);
  const user = getUser(
    db,
    db.prepare("SELECT id FROM users WHERE email = ?").get(email).id,
  );
  if (!db.prepare("SELECT 1 FROM addresses WHERE user_id = ?").get(user.id)) {
    saveAddress(db, user, {
      label: "Home",
      full_name: `${firstName} Example`,
      line1: "1 Example Street",
      city: "Bilbao",
      postal_code: "48001",
      country: "ES",
      is_default: true,
    });
  }
  if (planCode) {
    db.prepare(
      `
        INSERT INTO memberships (user_id, plan_id, started_at, expires_at, payment_reference)
        VALUES (?, (SELECT id FROM plans WHERE code = ?), ?, ?, 'SEED')
        ON CONFLICT (user_id) DO NOTHING
      `,
    ).run(user.id, planCode, EPOCH, FAR_FUTURE);
  }
  return user;
}

// A delivered order so returns can be tried right away; the fixed key keeps reruns from
// creating another.
function seedSampleOrder(db, customer, manager) {
  const existing = db
    .prepare(
      `
        SELECT id
        FROM orders
        WHERE user_id = ? AND idempotency_key = 'seed-order-1'
      `,
    )
    .get(customer.id);
  if (existing) return existing.id;
  const owner = { user: customer };
  addToCart(db, owner, "dot-grid-notebook", 2);
  addToCart(db, owner, "enamel-mug", 2);
  const addressId = db
    .prepare("SELECT id FROM addresses WHERE user_id = ? AND is_default = 1")
    .get(customer.id).id;
  const { order } = placeOrder(db, customer, {
    addressId,
    cardNumber: TEST_CARD,
    idempotencyKey: "seed-order-1",
  });
  for (const status of ["packed", "in_transit", "delivered"])
    advanceShipment(db, manager, order.id, status, "Seed data");
  return order.id;
}

export { nowIso };
