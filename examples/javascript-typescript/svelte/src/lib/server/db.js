import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import { DatabaseSync } from "node:sqlite";

/** @typedef {DatabaseSync} Database */

export const DEFAULT_DB_PATH = process.env.STORE_DB ?? "data/store.db";

// Append-only: each entry runs once, in order, and is recorded in schema_migrations.
const MIGRATIONS = [
  `
    CREATE TABLE users (
      id INTEGER PRIMARY KEY,
      email TEXT NOT NULL UNIQUE COLLATE NOCASE,
      name TEXT NOT NULL,
      password_hash TEXT NOT NULL,
      role TEXT NOT NULL DEFAULT 'customer' CHECK (role IN ('customer','support','manager')),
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
      line1 TEXT NOT NULL,
      city TEXT NOT NULL,
      postcode TEXT NOT NULL,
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
      summary TEXT NOT NULL,
      description TEXT NOT NULL,
      price_cents INTEGER NOT NULL CHECK (price_cents > 0),
      stock INTEGER NOT NULL CHECK (stock >= 0),
      members_only INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE product_photos (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products ON DELETE CASCADE,
      file TEXT NOT NULL,
      alt TEXT NOT NULL,
      position INTEGER NOT NULL
    );
    CREATE TABLE stock_movements (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products,
      delta INTEGER NOT NULL,
      reason TEXT NOT NULL CHECK (reason IN ('sale','cancellation','return','restock')),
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
      token TEXT UNIQUE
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
      price_cents INTEGER NOT NULL,
      discount_percent INTEGER NOT NULL,
      free_shipping INTEGER NOT NULL
    );
    CREATE TABLE memberships (
      user_id INTEGER PRIMARY KEY REFERENCES users ON DELETE CASCADE,
      plan_id INTEGER NOT NULL REFERENCES plans,
      started_at TEXT NOT NULL
    );
    CREATE TABLE coupons (
      id INTEGER PRIMARY KEY,
      code TEXT NOT NULL UNIQUE COLLATE NOCASE,
      kind TEXT NOT NULL CHECK (kind IN ('percent','fixed')),
      amount INTEGER NOT NULL,
      starts_at TEXT NOT NULL,
      ends_at TEXT NOT NULL,
      min_subtotal_cents INTEGER NOT NULL DEFAULT 0,
      members_only INTEGER NOT NULL DEFAULT 0,
      usage_limit INTEGER
    );
    CREATE TABLE return_policies (
      id INTEGER PRIMARY KEY,
      version INTEGER NOT NULL UNIQUE,
      window_days INTEGER NOT NULL,
      restocking_fee_percent INTEGER NOT NULL,
      active INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE orders (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users,
      idempotency_key TEXT NOT NULL,
      policy_id INTEGER NOT NULL REFERENCES return_policies,
      coupon_id INTEGER REFERENCES coupons,
      address TEXT NOT NULL,
      subtotal_cents INTEGER NOT NULL,
      discount_cents INTEGER NOT NULL,
      shipping_cents INTEGER NOT NULL,
      total_cents INTEGER NOT NULL,
      refunded_cents INTEGER NOT NULL DEFAULT 0,
      status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending','packed','in_transit','delivered','cancelled')),
      tracking_number TEXT,
      created_at TEXT NOT NULL,
      delivered_at TEXT,
      UNIQUE (user_id, idempotency_key)
    );
    CREATE TABLE coupon_redemptions (
      coupon_id INTEGER NOT NULL REFERENCES coupons,
      user_id INTEGER NOT NULL REFERENCES users,
      order_id INTEGER NOT NULL REFERENCES orders,
      PRIMARY KEY (coupon_id, user_id)
    );
    CREATE TABLE order_lines (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products,
      name TEXT NOT NULL,
      unit_price_cents INTEGER NOT NULL,
      quantity INTEGER NOT NULL,
      paid_cents INTEGER NOT NULL
    );
    CREATE TABLE shipment_events (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders ON DELETE CASCADE,
      from_status TEXT,
      to_status TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE payments (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users,
      order_id INTEGER REFERENCES orders,
      kind TEXT NOT NULL CHECK (kind IN ('charge','refund','membership')),
      amount_cents INTEGER NOT NULL,
      reference TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE returns (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders,
      status TEXT NOT NULL DEFAULT 'requested'
        CHECK (status IN ('requested','approved','rejected')),
      refund_cents INTEGER NOT NULL,
      reason TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE return_lines (
      return_id INTEGER NOT NULL REFERENCES returns ON DELETE CASCADE,
      line_id INTEGER NOT NULL REFERENCES order_lines,
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      PRIMARY KEY (return_id, line_id)
    );
    CREATE TABLE outbox (
      id INTEGER PRIMARY KEY,
      recipient TEXT NOT NULL,
      subject TEXT NOT NULL,
      body TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
  `,
  // Orders point at a policy version, so a version's terms must never change after publishing.
  `
    CREATE UNIQUE INDEX one_active_policy ON return_policies (active)
      WHERE active = 1;
    CREATE TRIGGER return_policy_terms_immutable BEFORE UPDATE OF version,
        window_days,
        restocking_fee_percent ON return_policies
        BEGIN
          SELECT RAISE(ABORT,
            'return policy versions are immutable; publish a new version');
        END;
    CREATE TRIGGER return_policy_in_use BEFORE DELETE ON return_policies WHEN EXISTS (SELECT 1
      FROM orders
      WHERE policy_id = OLD.id) BEGIN SELECT RAISE(ABORT,
        'return policy is referenced by orders'); END;
  `,
];

let db = null;

/** Opens (and migrates) a database; `:memory:` gives an isolated one for tests. */
export function openDatabase(path = DEFAULT_DB_PATH) {
  if (path !== ":memory:") mkdirSync(dirname(path), { recursive: true });
  const db = new DatabaseSync(path);
  db.exec("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;");
  migrate(db);
  return db;
}

/** @param {Database} db */
export function migrate(db) {
  db.exec(
    "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY)",
  );
  const applied = new Set(
    db
      .prepare("SELECT version FROM schema_migrations")
      .all()
      .map((row) => row.version),
  );
  MIGRATIONS.forEach((sql, index) => {
    const version = index + 1;
    if (applied.has(version)) return;
    transaction(db, () => {
      db.exec(sql);
      db.prepare("INSERT INTO schema_migrations (version) VALUES (?)").run(
        version,
      );
    });
  });
}

/** The app-wide connection, opened on first use. */
export function getDb() {
  db ??= openDatabase();
  return db;
}

/**
 * Runs `work` in one write transaction; nested calls join the outer one.
 * BEGIN IMMEDIATE takes SQLite's write lock up front, so stock checks and
 * updates cannot interleave.
 * @template T @param {Database} db @param {() => T} work @returns {T}
 */
export function transaction(db, work) {
  if (db.isTransaction) return work();
  db.exec("BEGIN IMMEDIATE");
  try {
    const result = work();
    db.exec("COMMIT");
    return result;
  } catch (failure) {
    db.exec("ROLLBACK");
    throw failure;
  }
}

/** @param {Database} db @returns {number} */
export function insert(db, sql, ...params) {
  return Number(db.prepare(sql).run(...params).lastInsertRowid);
}
