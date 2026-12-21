import { DatabaseSync } from "node:sqlite";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

export type Db = DatabaseSync;

// Each entry is one migration; append new ones, never edit applied ones.
const MIGRATIONS: string[] = [
  `
    CREATE TABLE plans (
      code TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      monthly_fee_cents INTEGER NOT NULL,
      discount_percent INTEGER NOT NULL CHECK (discount_percent BETWEEN 0 AND 100),
      free_shipping INTEGER NOT NULL
    );
    CREATE TABLE users (
      id INTEGER PRIMARY KEY,
      email TEXT NOT NULL UNIQUE COLLATE NOCASE,
      name TEXT NOT NULL,
      role TEXT NOT NULL CHECK (role IN ('customer', 'support', 'manager')),
      password_hash TEXT NOT NULL,
      plan_code TEXT REFERENCES plans(code)
    );
    CREATE TABLE sessions (
      token TEXT PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE
    );
    CREATE TABLE addresses (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id),
      line1 TEXT NOT NULL,
      city TEXT NOT NULL,
      postal_code TEXT NOT NULL,
      country TEXT NOT NULL,
      is_default INTEGER NOT NULL DEFAULT 0
    );
    CREATE UNIQUE INDEX one_default_address ON addresses(user_id)
      WHERE is_default = 1;
    CREATE TABLE membership_charges (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id),
      plan_code TEXT NOT NULL REFERENCES plans(code),
      amount_cents INTEGER NOT NULL,
      reference TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE categories (
      id INTEGER PRIMARY KEY,
      slug TEXT NOT NULL UNIQUE,
      name TEXT NOT NULL
    );
    CREATE TABLE products (
      id INTEGER PRIMARY KEY,
      slug TEXT NOT NULL UNIQUE,
      category_id INTEGER NOT NULL REFERENCES categories(id),
      name TEXT NOT NULL,
      description TEXT NOT NULL,
      price_cents INTEGER NOT NULL CHECK (price_cents > 0),
      stock INTEGER NOT NULL DEFAULT 0 CHECK (stock >= 0),
      members_only INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE product_images (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products(id),
      position INTEGER NOT NULL,
      path TEXT NOT NULL,
      alt_text TEXT NOT NULL,
      credit TEXT NOT NULL
    );
    CREATE TABLE stock_movements (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products(id),
      delta INTEGER NOT NULL,
      reason TEXT NOT NULL CHECK (reason IN ('sale', 'cancellation', 'return', 'restock')),
      order_id INTEGER,
      created_at TEXT NOT NULL
    );
    CREATE TABLE favorites (
      user_id INTEGER NOT NULL REFERENCES users(id),
      product_id INTEGER NOT NULL REFERENCES products(id),
      PRIMARY KEY (user_id, product_id)
    );
    CREATE TABLE carts (
      id INTEGER PRIMARY KEY,
      user_id INTEGER UNIQUE REFERENCES users(id),
      guest_token TEXT UNIQUE
    );
    CREATE TABLE cart_items (
      cart_id INTEGER NOT NULL REFERENCES carts(id) ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products(id),
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      PRIMARY KEY (cart_id, product_id)
    );
    CREATE TABLE coupons (
      code TEXT PRIMARY KEY,
      kind TEXT NOT NULL CHECK (kind IN ('percent', 'fixed')),
      value INTEGER NOT NULL CHECK (value > 0),
      min_subtotal_cents INTEGER NOT NULL DEFAULT 0,
      members_only INTEGER NOT NULL DEFAULT 0,
      valid_from TEXT NOT NULL,
      valid_until TEXT NOT NULL,
      usage_limit INTEGER,
      active INTEGER NOT NULL DEFAULT 1
    );
    CREATE TABLE return_policies (
      id INTEGER PRIMARY KEY,
      version INTEGER NOT NULL UNIQUE,
      window_days INTEGER NOT NULL CHECK (window_days >= 0),
      restocking_fee_percent INTEGER NOT NULL CHECK (restocking_fee_percent BETWEEN 0 AND 100),
      summary TEXT NOT NULL,
      active INTEGER NOT NULL DEFAULT 0
    );
    CREATE UNIQUE INDEX one_active_policy ON return_policies(active)
      WHERE active = 1;
    CREATE TABLE orders (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id),
      idempotency_key TEXT NOT NULL,
      status TEXT NOT NULL
        CHECK (status IN ('pending', 'packed', 'in_transit', 'delivered', 'cancelled')),
      address TEXT NOT NULL,
      subtotal_cents INTEGER NOT NULL,
      discount_cents INTEGER NOT NULL,
      shipping_cents INTEGER NOT NULL,
      total_cents INTEGER NOT NULL,
      refunded_cents INTEGER NOT NULL DEFAULT 0,
      coupon_code TEXT REFERENCES coupons(code),
      policy_id INTEGER NOT NULL REFERENCES return_policies(id),
      tracking_number TEXT,
      created_at TEXT NOT NULL,
      delivered_at TEXT,
      UNIQUE (user_id, idempotency_key),
      CHECK (refunded_cents BETWEEN 0 AND total_cents)
    );
    CREATE TABLE order_lines (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      product_id INTEGER NOT NULL REFERENCES products(id),
      name TEXT NOT NULL,
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      unit_price_cents INTEGER NOT NULL,
      paid_cents INTEGER NOT NULL
    );
    CREATE TABLE coupon_redemptions (
      coupon_code TEXT NOT NULL REFERENCES coupons(code),
      user_id INTEGER NOT NULL REFERENCES users(id),
      order_id INTEGER NOT NULL REFERENCES orders(id),
      PRIMARY KEY (coupon_code, user_id)
    );
    CREATE TABLE payments (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      kind TEXT NOT NULL CHECK (kind IN ('charge', 'refund')),
      amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
      reference TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE tracking_events (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      status TEXT NOT NULL,
      note TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE returns (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      line_id INTEGER NOT NULL REFERENCES order_lines(id),
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      status TEXT NOT NULL DEFAULT 'requested'
        CHECK (status IN ('requested', 'approved', 'rejected')),
      refund_cents INTEGER NOT NULL CHECK (refund_cents >= 0),
      reason TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE outbox_emails (
      id INTEGER PRIMARY KEY,
      recipient TEXT NOT NULL,
      subject TEXT NOT NULL,
      body TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
  `,
];

export function openDatabase(path = ":memory:"): Db {
  if (path !== ":memory:") mkdirSync(dirname(path), { recursive: true });
  const db = new DatabaseSync(path);
  db.exec("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;");
  migrate(db);
  return db;
}

export function migrate(db: Db): number {
  db.exec(
    "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY)",
  );
  const row = db
    .prepare("SELECT MAX(version) AS version FROM schema_migrations")
    .get() as { version: number | null };
  let version = row.version ?? 0;
  for (; version < MIGRATIONS.length; version++) {
    transaction(db, () => {
      db.exec(MIGRATIONS[version]);
      db.prepare("INSERT INTO schema_migrations (version) VALUES (?)").run(
        version + 1,
      );
    });
  }
  return version;
}

// BEGIN IMMEDIATE takes the write lock up front; nested calls join the outer transaction.
export function transaction<T>(db: Db, work: () => T): T {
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

let shared: Db | null = null;

export function useDb(): Db {
  shared ??= openDatabase(process.env.STORE_DB_PATH ?? ".data/store.sqlite");
  return shared;
}

export function isoNow(now = new Date()): string {
  return now.toISOString();
}
