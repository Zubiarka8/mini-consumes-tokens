import { run, transaction, type Db } from "./db.ts";
import { hashPassword, type Role } from "./auth.ts";
import { addAddress } from "./account.ts";
import { addToCart, cartForUser } from "./cart.ts";
import { advanceShipment, checkout } from "./orders.ts";

const DAY = 86_400_000;
export const SEED_CARD = "4242 4242 4242 4242";
export const SEED_USERS: {
  email: string;
  name: string;
  role: Role;
  plan?: string;
}[] = [
  { email: "customer@shop.test", name: "Casey Customer", role: "customer" },
  {
    email: "member@shop.test",
    name: "Morgan Member",
    role: "customer",
    plan: "plus",
  },
  { email: "support@shop.test", name: "Sam Support", role: "support" },
  { email: "manager@shop.test", name: "Mia Manager", role: "manager" },
];
const CATEGORIES = [
  ["stationery", "Stationery"],
  ["outdoor", "Outdoor"],
  ["kitchen", "Kitchen"],
];
// slug, category, name, description, price cents, stock, members only, photo count, photo alt text
const PRODUCTS: [
  string,
  string,
  string,
  string,
  number,
  number,
  number,
  number,
  string,
][] = [
  [
    "dot-grid-notebook",
    "stationery",
    "Dot grid notebook",
    "A5 lay-flat notebook with 160 pages of 100 gsm dotted paper.",
    1450,
    40,
    0,
    2,
    "Spiral-bound notebook",
  ],
  [
    "fountain-pen",
    "stationery",
    "Fountain pen",
    "Steel medium nib with a converter and two ink cartridges.",
    4800,
    12,
    0,
    2,
    "Fountain pen nib",
  ],
  [
    "archival-ink-set",
    "stationery",
    "Archival ink set",
    "Three waterproof pigment inks in glass bottles.",
    2200,
    0,
    0,
    2,
    "Glass inkwell",
  ],
  [
    "brass-pencil-case",
    "stationery",
    "Brass pencil case",
    "Hinged case that holds twelve pencils and a sharpener.",
    1900,
    25,
    0,
    2,
    "Pencil cases",
  ],
  [
    "compact-tent",
    "outdoor",
    "Compact tent",
    "Two-person dome tent that packs to the size of a loaf of bread.",
    18900,
    5,
    0,
    2,
    "Dome tent at a campsite",
  ],
  [
    "field-binoculars",
    "outdoor",
    "Field binoculars",
    "8×30 binoculars with a rubber armour and neck strap.",
    12900,
    8,
    1,
    2,
    "Pair of binoculars",
  ],
  [
    "trail-water-bottle",
    "outdoor",
    "Trail water bottle",
    "Insulated 750 ml steel bottle that keeps drinks cold for a day.",
    2400,
    60,
    0,
    1,
    "Reusable water bottles",
  ],
  [
    "wool-beanie",
    "outdoor",
    "Wool beanie",
    "Rib-knit merino beanie in a single size.",
    2600,
    30,
    0,
    2,
    "Knit cap with scarf",
  ],
  [
    "enamel-mug",
    "kitchen",
    "Enamel mug",
    "Chip-resistant 350 ml enamel mug for the trail or the desk.",
    1600,
    50,
    0,
    2,
    "Enamel mug",
  ],
  [
    "pour-over-kettle",
    "kitchen",
    "Pour-over kettle",
    "Gooseneck kettle for a slow, steady pour.",
    5400,
    10,
    0,
    2,
    "Kettle",
  ],
  [
    "walnut-cutting-board",
    "kitchen",
    "Walnut cutting board",
    "End-grain walnut board, 40 × 28 cm.",
    4200,
    15,
    0,
    2,
    "Wooden cutting board",
  ],
  [
    "copper-saucepan",
    "kitchen",
    "Copper saucepan",
    "Tin-lined copper saucepan, 16 cm, for members.",
    8900,
    6,
    1,
    0,
    "",
  ],
];
const TABLES = [
  "outbox",
  "return_lines",
  "return_requests",
  "tracking_events",
  "payments",
  "coupon_redemptions",
  "order_lines",
  "orders",
  "stock_movements",
  "cart_items",
  "carts",
  "favorites",
  "product_images",
  "products",
  "categories",
  "addresses",
  "sessions",
  "users",
  "coupons",
  "plans",
  "return_policies",
];

// Rebuilds the same shop every time; only the sample order dates follow `now`
// so its return window stays open.
export function seed(db: Db, password: string, now: Date = new Date()): void {
  transaction(db, () => {
    for (const table of TABLES) run(db, `DELETE FROM ${table}`);
    run(
      db,
      `INSERT INTO plans (slug, name, price_cents, discount_percent, free_shipping)
        VALUES ('basic', 'Basic', 1900, 5, 0), ('plus', 'Plus', 4900, 10, 1)`,
    );
    run(
      db,
      `INSERT
          INTO coupons (code, kind, value, starts_at, ends_at,
          min_subtotal_cents, members_only, usage_limit)
        VALUES
      ('WELCOME10', 'percent', 10, NULL, NULL, 0, 0, NULL),
      ('SAVE5', 'fixed', 500, NULL, NULL, 4000, 0, 100),
      ('MEMBERS15', 'percent', 15, NULL, NULL, 0, 1, NULL),
      ('SPRING20', 'percent', 20, '2026-03-01T00:00:00.000Z',
        '2026-05-31T23:59:59.000Z', 0, 0, NULL)`,
    );
    run(
      db,
      `INSERT INTO return_policies (version, window_days, restocking_fee_percent, active)
        VALUES (1, 14, 10, 0), (2, 30, 5, 1)`,
    );
    CATEGORIES.forEach(([slug, name]) =>
      run(db, "INSERT INTO categories (slug, name) VALUES (?, ?)", slug, name),
    );
    for (const [
      slug,
      category,
      name,
      description,
      price,
      stock,
      membersOnly,
      photos,
      alt,
    ] of PRODUCTS) {
      const id = run(
        db,
        `INSERT
            INTO products (slug, category_id, name, description, price_cents,
            stock, members_only)
        SELECT ?, id, ?, ?, ?, ?, ? FROM categories WHERE slug = ?`,
        slug,
        name,
        description,
        price,
        stock,
        membersOnly,
        category,
      ).id;
      for (let index = 1; index <= photos; index++) {
        run(
          db,
          "INSERT INTO product_images (product_id, file, alt, position) VALUES (?, ?, ?, ?)",
          id,
          `/photos/${slug}-${index}.jpg`,
          `${name}: ${index === 1 ? alt : "in use"}`,
          index,
        );
      }
    }
    const hash = hashPassword(password);
    for (const user of SEED_USERS) {
      run(
        db,
        `INSERT INTO users (email, name, password_hash, role, plan_id, member_until)
        VALUES (?, ?, ?, ?, (SELECT id FROM plans WHERE slug = ?), ?)`,
        user.email,
        user.name,
        hash,
        user.role,
        user.plan ?? null,
        user.plan ? new Date(now.getTime() + 365 * DAY).toISOString() : null,
      );
    }
    const addressId = addAddress(db, 1, {
      label: "Home",
      line1: "12 Quay Street",
      city: "Galway",
      postal_code: "H91 X2Y3",
    });
    addAddress(db, 2, {
      label: "Home",
      line1: "4 Harbour Road",
      city: "Cork",
      postal_code: "T12 A1B2",
    });
    const cart = cartForUser(db, 1);
    addToCart(db, cart, 1, 2);
    addToCart(db, cart, 9, 1);
    const { orderId } = checkout(db, {
      userId: 1,
      addressId,
      cardNumber: SEED_CARD,
      idempotencyKey: "seed-sample-order",
      now: new Date(now.getTime() - 6 * DAY),
    });
    advanceShipment(db, orderId, "packed", new Date(now.getTime() - 5 * DAY));
    advanceShipment(
      db,
      orderId,
      "in_transit",
      new Date(now.getTime() - 4 * DAY),
    );
    advanceShipment(
      db,
      orderId,
      "delivered",
      new Date(now.getTime() - 2 * DAY),
    );
    run(db, "DELETE FROM outbox");
  });
}
