import { DatabaseSync } from "node:sqlite";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

// Ordered schema migrations; PRAGMA user_version records how many have run.
const MIGRATIONS = [
  `
    CREATE TABLE users (
      id INTEGER PRIMARY KEY,
      email TEXT NOT NULL UNIQUE COLLATE NOCASE,
      name TEXT NOT NULL,
      password_hash TEXT NOT NULL,
      role TEXT NOT NULL DEFAULT 'customer' CHECK (role IN ('customer', 'support', 'manager')),
      created_at TEXT NOT NULL
    );

    CREATE TABLE sessions (
      token TEXT PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
      expires_at TEXT NOT NULL
    );

    CREATE TABLE addresses (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
      label TEXT NOT NULL,
      full_name TEXT NOT NULL,
      line1 TEXT NOT NULL,
      city TEXT NOT NULL,
      postal_code TEXT NOT NULL,
      country TEXT NOT NULL,
      is_default INTEGER NOT NULL DEFAULT 0
    );

    CREATE UNIQUE INDEX one_default_address ON addresses (user_id)
    WHERE is_default = 1;

    CREATE TABLE categories (
      id INTEGER PRIMARY KEY,
      slug TEXT NOT NULL UNIQUE,
      name TEXT NOT NULL
    );

    CREATE TABLE products (
      id INTEGER PRIMARY KEY,
      slug TEXT NOT NULL UNIQUE,
      category_id INTEGER NOT NULL REFERENCES categories,
      name TEXT NOT NULL,
      description TEXT NOT NULL,
      price_cents INTEGER NOT NULL CHECK (price_cents > 0),
      stock INTEGER NOT NULL CHECK (stock >= 0),
      members_only INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE product_images (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products ON DELETE CASCADE,
      position INTEGER NOT NULL,
      path TEXT NOT NULL,
      alt_text TEXT NOT NULL,
      UNIQUE (product_id, position)
    );

    CREATE TABLE stock_movements (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products,
      delta INTEGER NOT NULL,
      reason TEXT NOT NULL CHECK (reason IN ('sale', 'cancellation', 'return', 'restock')),
      order_id INTEGER,
      created_at TEXT NOT NULL
    );

    CREATE TABLE favorites (
      user_id INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products ON DELETE CASCADE,
      PRIMARY KEY (user_id, product_id)
    );

    CREATE TABLE carts (
      id INTEGER PRIMARY KEY,
      user_id INTEGER UNIQUE REFERENCES users ON DELETE CASCADE,
      guest_token TEXT UNIQUE
    );

    CREATE TABLE cart_items (
      cart_id INTEGER NOT NULL REFERENCES carts ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products,
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      PRIMARY KEY (cart_id, product_id)
    );

    CREATE TABLE plans (
      id INTEGER PRIMARY KEY,
      code TEXT NOT NULL UNIQUE,
      name TEXT NOT NULL,
      monthly_fee_cents INTEGER NOT NULL,
      discount_percent INTEGER NOT NULL,
      free_shipping INTEGER NOT NULL
    );

    CREATE TABLE memberships (
      user_id INTEGER PRIMARY KEY REFERENCES users ON DELETE CASCADE,
      plan_id INTEGER NOT NULL REFERENCES plans,
      started_at TEXT NOT NULL,
      expires_at TEXT NOT NULL,
      payment_reference TEXT NOT NULL
    );

    CREATE TABLE coupons (
      id INTEGER PRIMARY KEY,
      code TEXT NOT NULL UNIQUE COLLATE NOCASE,
      kind TEXT NOT NULL CHECK (kind IN ('percent', 'fixed')),
      value INTEGER NOT NULL CHECK (value > 0),
      min_subtotal_cents INTEGER NOT NULL DEFAULT 0,
      members_only INTEGER NOT NULL DEFAULT 0,
      valid_from TEXT NOT NULL,
      valid_until TEXT NOT NULL,
      usage_limit INTEGER,
      times_used INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE return_policies (
      version INTEGER PRIMARY KEY,
      window_days INTEGER NOT NULL,
      restocking_fee_percent INTEGER NOT NULL,
      is_active INTEGER NOT NULL,
      summary TEXT NOT NULL
    );

    CREATE UNIQUE INDEX one_active_policy ON return_policies (is_active)
    WHERE is_active = 1;

    CREATE TABLE orders (
      id INTEGER PRIMARY KEY,
      number TEXT NOT NULL UNIQUE,
      user_id INTEGER NOT NULL REFERENCES users,
      idempotency_key TEXT NOT NULL,
      status TEXT NOT NULL CHECK (status IN ('placed', 'cancelled')),
      subtotal_cents INTEGER NOT NULL,
      discount_cents INTEGER NOT NULL,
      shipping_cents INTEGER NOT NULL,
      total_cents INTEGER NOT NULL,
      refunded_cents INTEGER NOT NULL DEFAULT 0 CHECK (refunded_cents <= total_cents),
      coupon_code TEXT,
      policy_version INTEGER NOT NULL REFERENCES return_policies,
      shipping_address TEXT NOT NULL,
      payment_reference TEXT NOT NULL,
      created_at TEXT NOT NULL,
      UNIQUE (user_id, idempotency_key)
    );

    CREATE TABLE order_items (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products,
      name TEXT NOT NULL,
      unit_price_cents INTEGER NOT NULL,
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      returned_quantity INTEGER NOT NULL DEFAULT 0 CHECK (
        returned_quantity BETWEEN 0 AND quantity
      )
    );

    CREATE TABLE coupon_redemptions (
      coupon_id INTEGER NOT NULL REFERENCES coupons,
      user_id INTEGER NOT NULL REFERENCES users,
      order_id INTEGER NOT NULL REFERENCES orders,
      PRIMARY KEY (coupon_id, user_id)
    );

    CREATE TABLE shipments (
      order_id INTEGER PRIMARY KEY REFERENCES orders ON DELETE CASCADE,
      status TEXT NOT NULL CHECK (
        status IN ('pending', 'packed', 'in_transit', 'delivered', 'cancelled')
      ),
      tracking_number TEXT,
      delivered_at TEXT
    );

    CREATE TABLE tracking_events (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders ON DELETE CASCADE,
      status TEXT NOT NULL,
      note TEXT NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE returns (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders,
      status TEXT NOT NULL CHECK (status IN ('requested', 'approved', 'rejected')),
      reason TEXT NOT NULL,
      refund_cents INTEGER NOT NULL,
      created_at TEXT NOT NULL,
      decided_by INTEGER
    );

    CREATE TABLE return_items (
      return_id INTEGER NOT NULL REFERENCES returns ON DELETE CASCADE,
      order_item_id INTEGER NOT NULL REFERENCES order_items,
      quantity INTEGER NOT NULL CHECK (quantity > 0)
    );

    CREATE TABLE payments (
      id INTEGER PRIMARY KEY,
      kind TEXT NOT NULL CHECK (kind IN ('charge', 'refund')),
      amount_cents INTEGER NOT NULL,
      reference TEXT NOT NULL UNIQUE,
      description TEXT NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE mail_outbox (
      id INTEGER PRIMARY KEY,
      to_email TEXT NOT NULL,
      subject TEXT NOT NULL,
      body TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
  `,
];

export function openDatabase(file = ":memory:") {
  if (file !== ":memory:") mkdirSync(dirname(file), { recursive: true });
  const db = new DatabaseSync(file);
  db.exec(
    "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;",
  );
  migrate(db);
  return db;
}

export function migrate(db) {
  const applied = db.prepare("PRAGMA user_version").get().user_version;
  MIGRATIONS.slice(applied).forEach((sql, offset) => {
    transaction(db, () => {
      db.exec(sql);
      db.exec(`
        PRAGMA user_version = ${applied + offset + 1}
      `);
    });
  });
}

// BEGIN IMMEDIATE takes the write lock up front, so concurrent checkouts serialize instead of
// deadlocking.
export function transaction(db, work) {
  if (db.isTransaction) return work();
  db.exec("BEGIN IMMEDIATE");
  try {
    const result = work();
    db.exec("COMMIT");
    return result;
  } catch (error) {
    db.exec("ROLLBACK");
    throw error;
  }
}

export function nowIso(now = new Date()) {
  return now.toISOString();
}
