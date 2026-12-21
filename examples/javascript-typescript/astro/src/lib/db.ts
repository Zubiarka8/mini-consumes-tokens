import { DatabaseSync } from "node:sqlite";

export type Database = DatabaseSync;

// Append only: each entry runs once and bumps PRAGMA user_version.
const MIGRATIONS: string[] = [
  `
    CREATE TABLE users (
      id INTEGER PRIMARY KEY,
      email TEXT NOT NULL UNIQUE COLLATE NOCASE,
      name TEXT NOT NULL,
      password_hash TEXT NOT NULL,
      role TEXT NOT NULL CHECK (role IN ('customer','support','manager'))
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
      product_id INTEGER NOT NULL REFERENCES products ON DELETE CASCADE,
      position INTEGER NOT NULL,
      src TEXT NOT NULL,
      alt TEXT NOT NULL,
      PRIMARY KEY (product_id, position)
    );

    CREATE TABLE favorites (
      user_id INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products,
      PRIMARY KEY (user_id, product_id)
    );

    CREATE TABLE stock_movements (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products,
      delta INTEGER NOT NULL,
      reason TEXT NOT NULL CHECK (reason IN ('sale','cancellation','return','restock')),
      reference TEXT NOT NULL,
      created_at TEXT NOT NULL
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
      started_at TEXT NOT NULL,
      payment_ref TEXT NOT NULL
    );

    CREATE TABLE coupons (
      code TEXT PRIMARY KEY,
      kind TEXT NOT NULL CHECK (kind IN ('percent','fixed')),
      amount INTEGER NOT NULL,
      starts_at TEXT NOT NULL,
      ends_at TEXT NOT NULL,
      min_subtotal_cents INTEGER NOT NULL DEFAULT 0,
      members_only INTEGER NOT NULL DEFAULT 0,
      usage_limit INTEGER,
      used_count INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE return_policies (
      version INTEGER PRIMARY KEY,
      window_days INTEGER NOT NULL,
      restocking_fee_percent INTEGER NOT NULL,
      active INTEGER NOT NULL,
      summary TEXT NOT NULL
    );

    CREATE TABLE orders (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users,
      status TEXT NOT NULL,
      address TEXT NOT NULL,
      subtotal_cents INTEGER NOT NULL,
      discount_cents INTEGER NOT NULL,
      shipping_cents INTEGER NOT NULL,
      total_cents INTEGER NOT NULL,
      refunded_cents INTEGER NOT NULL DEFAULT 0,
      coupon_code TEXT,
      policy_version INTEGER NOT NULL REFERENCES return_policies,
      tracking_number TEXT,
      payment_ref TEXT NOT NULL,
      idempotency_key TEXT NOT NULL,
      created_at TEXT NOT NULL,
      delivered_at TEXT,
      UNIQUE (user_id, idempotency_key)
    );

    CREATE TABLE order_lines (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products,
      name TEXT NOT NULL,
      unit_price_cents INTEGER NOT NULL,
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      returned_quantity INTEGER NOT NULL DEFAULT 0 CHECK (returned_quantity <= quantity)
    );

    CREATE TABLE coupon_redemptions (
      coupon_code TEXT NOT NULL REFERENCES coupons,
      user_id INTEGER NOT NULL REFERENCES users,
      order_id INTEGER NOT NULL REFERENCES orders,
      UNIQUE (coupon_code, user_id)
    );

    CREATE TABLE shipment_events (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders ON DELETE CASCADE,
      status TEXT NOT NULL,
      note TEXT NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE returns (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders ON DELETE CASCADE,
      status TEXT NOT NULL CHECK (status IN ('requested','approved','rejected')),
      refund_cents INTEGER NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE return_lines (
      return_id INTEGER NOT NULL REFERENCES returns ON DELETE CASCADE,
      order_line_id INTEGER NOT NULL REFERENCES order_lines,
      quantity INTEGER NOT NULL CHECK (quantity > 0)
    );

    CREATE TABLE outbox (
      id INTEGER PRIMARY KEY,
      recipient TEXT NOT NULL,
      subject TEXT NOT NULL,
      body TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
  `,
];

export function openDatabase(
  path: string = process.env.STORE_DB_PATH ?? "store.sqlite",
): Database {
  const db = new DatabaseSync(path);
  db.exec("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;");
  migrate(db);
  return db;
}

export function migrate(db: Database): number {
  let version = Number(
    (db.prepare("PRAGMA user_version").get() as { user_version: number })
      .user_version,
  );
  for (; version < MIGRATIONS.length; version++) {
    transaction(db, () => {
      db.exec(MIGRATIONS[version]);
      db.exec(`
        PRAGMA user_version = ${version + 1}
      `);
    });
  }
  return version;
}

// BEGIN IMMEDIATE takes SQLite's write lock up front, so stock reads inside are not raced by
// another writer.
export function transaction<T>(db: Database, work: () => T): T {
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

export function insertId(result: { lastInsertRowid: number | bigint }): number {
  return Number(result.lastInsertRowid);
}
