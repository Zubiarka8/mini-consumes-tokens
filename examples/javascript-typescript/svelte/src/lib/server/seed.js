import { addAddress, register } from "./accounts.js";
import { addItem, cartFor } from "./cart.js";
import { placeOrder } from "./checkout.js";
import { insert, transaction } from "./db.js";
import { advanceShipment } from "./shipping.js";

/** Fixed clock for seed rows so every run produces the same data. */
export const SEED_DATE = new Date("2026-12-01T09:00:00Z");
export const SEED_CARD = "4242424242424242";

const CATEGORIES = [
  ["stationery", "Stationery"],
  ["kitchen", "Kitchen"],
  ["outdoors", "Outdoors"],
];

// slug, category, name, price, stock, members only, photo count, summary
const PRODUCTS = [
  [
    "archival-ink-set",
    "stationery",
    "Archival Ink Set",
    1850,
    12,
    0,
    2,
    "Three pigment inks that stay put on paper.",
  ],
  [
    "brass-pencil-case",
    "stationery",
    "Brass Pencil Case",
    2400,
    0,
    0,
    2,
    "A hinged case that ages to a warm patina.",
  ],
  [
    "dot-grid-notebook",
    "stationery",
    "Dot Grid Notebook",
    1290,
    40,
    0,
    2,
    "A5, 160 pages of fountain-pen-friendly paper.",
  ],
  [
    "fountain-pen",
    "stationery",
    "Fountain Pen",
    6400,
    5,
    1,
    2,
    "A steel nib pen with a converter, for members.",
  ],
  [
    "enamel-mug",
    "kitchen",
    "Enamel Mug",
    1600,
    25,
    0,
    2,
    "A light camp mug with a rolled rim.",
  ],
  [
    "pour-over-kettle",
    "kitchen",
    "Pour-over Kettle",
    4800,
    7,
    0,
    2,
    "A gooseneck kettle for a slow, even pour.",
  ],
  [
    "walnut-cutting-board",
    "kitchen",
    "Walnut Cutting Board",
    3900,
    9,
    0,
    2,
    "End-grain walnut, oiled and ready to use.",
  ],
  [
    "linen-tea-towel",
    "kitchen",
    "Linen Tea Towel",
    950,
    30,
    0,
    0,
    "Stonewashed linen that dries glasses lint-free.",
  ],
  [
    "compact-tent",
    "outdoors",
    "Compact Tent",
    18900,
    3,
    0,
    2,
    "A two-person dome tent that packs small.",
  ],
  [
    "field-binoculars",
    "outdoors",
    "Field Binoculars",
    12900,
    4,
    1,
    2,
    "8×30 binoculars for birding, for members.",
  ],
  [
    "trail-water-bottle",
    "outdoors",
    "Trail Water Bottle",
    2200,
    0,
    0,
    1,
    "A 750 ml steel bottle with a loop cap.",
  ],
  [
    "wool-beanie",
    "outdoors",
    "Wool Beanie",
    2500,
    18,
    0,
    2,
    "A ribbed merino beanie for cold mornings.",
  ],
];

const PLANS = [
  ["member", "Member", 1500, 5, 0],
  ["plus", "Member Plus", 3900, 10, 1],
];

// code, kind, amount, starts, ends, min subtotal, members only, usage limit
const COUPONS = [
  ["WELCOME10", "percent", 10, "2026-01-01", "2027-12-31", 0, 0, null],
  ["SAVE5", "fixed", 500, "2026-01-01", "2027-12-31", 3000, 0, 100],
  ["MEMBERS15", "percent", 15, "2026-01-01", "2027-12-31", 0, 1, null],
  ["SPRING20", "percent", 20, "2026-03-01", "2026-05-31", 0, 0, 50],
];

export const SEED_USERS = [
  ["customer@example.test", "Ana Customer", "customer"],
  ["other@example.test", "Oto Customer", "customer"],
  ["support@example.test", "Sam Support", "support"],
  ["manager@example.test", "Mia Manager", "manager"],
];

/** Fills an empty, migrated database with the deterministic demo store. */
export function seed(db, password) {
  if (db.prepare("SELECT 1 FROM users").get())
    throw new Error(
      "Seed needs an empty database; run the seed script with a fresh file.",
    );
  const at = SEED_DATE;
  const ids = transaction(db, () => {
    const categoryIds = Object.fromEntries(
      CATEGORIES.map(([slug, name]) => [
        slug,
        insert(
          db,
          "INSERT INTO categories (slug, name) VALUES (?, ?)",
          slug,
          name,
        ),
      ]),
    );
    const productIds = {};
    for (const [
      slug,
      category,
      name,
      price,
      stock,
      membersOnly,
      photos,
      summary,
    ] of PRODUCTS) {
      const id = insert(
        db,
        `INSERT
            INTO products (slug, category_id, name, summary, description,
            price_cents, stock, members_only)
          VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
        slug,
        categoryIds[category],
        name,
        summary,
        `${summary} Made for everyday use and backed by our returns policy.`,
        price,
        stock,
        membersOnly,
      );
      for (let position = 1; position <= photos; position += 1) {
        db.prepare(
          "INSERT INTO product_photos (product_id, file, alt, position) VALUES (?, ?, ?, ?)",
        ).run(
          id,
          `${slug}-${position}.jpg`,
          `${name}, photo ${position}`,
          position,
        );
      }
      productIds[slug] = id;
    }
    for (const plan of PLANS)
      db.prepare(
        `INSERT INTO plans (code, name, price_cents, discount_percent, free_shipping)
          VALUES (?, ?, ?, ?, ?)`,
      ).run(...plan);
    for (const [
      code,
      kind,
      amount,
      starts,
      ends,
      min,
      membersOnly,
      limit,
    ] of COUPONS) {
      db.prepare(
        `INSERT
            INTO coupons (code, kind, amount, starts_at, ends_at,
            min_subtotal_cents, members_only, usage_limit)
          VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
      ).run(
        code,
        kind,
        amount,
        `${starts}T00:00:00.000Z`,
        `${ends}T23:59:59.999Z`,
        min,
        membersOnly,
        limit,
      );
    }
    db.prepare(
      `INSERT INTO return_policies (version, window_days, restocking_fee_percent, active)
        VALUES (1, 14, 0, 0), (2, 30, 10, 1)`,
    ).run();
    const userIds = SEED_USERS.map(([email, name, role]) =>
      register(db, { email, name, password }, role, at),
    );
    for (const userId of userIds.slice(0, 2))
      addAddress(db, userId, {
        label: "Home",
        line1: "1 Example Street",
        city: "Sampleton",
        postcode: "00001",
        country: "Spain",
      });
    return { productIds, userIds };
  });

  const [customerId, , , managerId] = ids.userIds;
  const cartId = cartFor(db, { userId: customerId });
  addItem(db, cartId, ids.productIds["enamel-mug"], 1);
  addItem(db, cartId, ids.productIds["dot-grid-notebook"], 2);
  const addressId = db
    .prepare("SELECT id FROM addresses WHERE user_id = ?")
    .get(customerId).id;
  const user = {
    id: customerId,
    email: SEED_USERS[0][0],
    name: SEED_USERS[0][1],
  };
  const { orderId } = placeOrder(
    db,
    {
      user,
      cartId,
      card: SEED_CARD,
      idempotencyKey: "seed-order-1",
      addressId,
    },
    undefined,
    at,
  );
  const manager = { id: managerId, role: "manager" };
  ["packed", "in_transit", "delivered"].forEach((status, step) =>
    advanceShipment(
      db,
      orderId,
      status,
      manager,
      new Date(at.getTime() + (step + 1) * 86_400_000),
    ),
  );
  return { ...ids, orderId };
}
