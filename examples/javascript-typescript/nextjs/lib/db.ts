import { DatabaseSync } from "node:sqlite";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

export type Db = DatabaseSync;
type Param = string | number | null;

const MIGRATIONS: string[] = [
  `
    CREATE TABLE users (
      id INTEGER PRIMARY KEY,
      email TEXT NOT NULL UNIQUE COLLATE NOCASE,
      name TEXT NOT NULL,
      password_hash TEXT NOT NULL,
      role TEXT NOT NULL CHECK (role IN ('customer','support','manager')),
      plan_id INTEGER REFERENCES plans(id),
      member_until TEXT
    );
    CREATE TABLE sessions (
      token TEXT PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
      created_at TEXT NOT NULL
    );
    CREATE TABLE addresses (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
      label TEXT NOT NULL,
      line1 TEXT NOT NULL,
      city TEXT NOT NULL,
      postal_code TEXT NOT NULL,
      is_default INTEGER NOT NULL DEFAULT 0
    );
    CREATE UNIQUE INDEX one_default_address ON addresses(user_id)
      WHERE is_default = 1;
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
      price_cents INTEGER NOT NULL CHECK (price_cents >= 0),
      stock INTEGER NOT NULL CHECK (stock >= 0),
      members_only INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE product_images (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
      file TEXT NOT NULL,
      alt TEXT NOT NULL,
      position INTEGER NOT NULL
    );
    CREATE TABLE favorites (
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
      PRIMARY KEY (user_id, product_id)
    );
    CREATE TABLE stock_movements (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products(id),
      delta INTEGER NOT NULL,
      reason TEXT NOT NULL CHECK (reason IN ('sale','cancellation','return','restock')),
      ref TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE carts (
      id INTEGER PRIMARY KEY,
      token TEXT UNIQUE,
      user_id INTEGER UNIQUE REFERENCES users(id) ON DELETE CASCADE
    );
    CREATE TABLE cart_items (
      cart_id INTEGER NOT NULL REFERENCES carts(id) ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products(id),
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      PRIMARY KEY (cart_id, product_id)
    );
    CREATE TABLE plans (
      id INTEGER PRIMARY KEY,
      slug TEXT NOT NULL UNIQUE,
      name TEXT NOT NULL,
      price_cents INTEGER NOT NULL,
      discount_percent INTEGER NOT NULL CHECK (discount_percent BETWEEN 0 AND 100),
      free_shipping INTEGER NOT NULL
    );
    CREATE TABLE coupons (
      id INTEGER PRIMARY KEY,
      code TEXT NOT NULL UNIQUE,
      kind TEXT NOT NULL CHECK (kind IN ('percent','fixed')),
      value INTEGER NOT NULL CHECK (value > 0),
      starts_at TEXT,
      ends_at TEXT,
      min_subtotal_cents INTEGER NOT NULL DEFAULT 0,
      members_only INTEGER NOT NULL DEFAULT 0,
      usage_limit INTEGER,
      active INTEGER NOT NULL DEFAULT 1
    );
    CREATE TABLE return_policies (
      id INTEGER PRIMARY KEY,
      version INTEGER NOT NULL UNIQUE,
      window_days INTEGER NOT NULL CHECK (window_days > 0),
      restocking_fee_percent INTEGER NOT NULL CHECK (restocking_fee_percent BETWEEN 0 AND 100),
      active INTEGER NOT NULL DEFAULT 0
    );
    CREATE UNIQUE INDEX one_active_policy ON return_policies(active)
      WHERE active = 1;
    CREATE TABLE orders (
      id INTEGER PRIMARY KEY,
      number TEXT UNIQUE,
      user_id INTEGER NOT NULL REFERENCES users(id),
      status TEXT NOT NULL
        CHECK (status IN ('pending','packed','in_transit','delivered','cancelled')),
      address TEXT NOT NULL,
      subtotal_cents INTEGER NOT NULL,
      discount_cents INTEGER NOT NULL,
      shipping_cents INTEGER NOT NULL,
      total_cents INTEGER NOT NULL,
      refunded_cents INTEGER NOT NULL DEFAULT 0 CHECK (refunded_cents <= total_cents),
      coupon_id INTEGER REFERENCES coupons(id),
      policy_id INTEGER NOT NULL REFERENCES return_policies(id),
      idempotency_key TEXT NOT NULL UNIQUE,
      tracking_number TEXT,
      delivered_at TEXT,
      created_at TEXT NOT NULL
    );
    CREATE TABLE order_lines (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      product_id INTEGER NOT NULL REFERENCES products(id),
      name TEXT NOT NULL,
      unit_price_cents INTEGER NOT NULL,
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      paid_cents INTEGER NOT NULL
    );
    CREATE TABLE coupon_redemptions (
      coupon_id INTEGER NOT NULL REFERENCES coupons(id),
      user_id INTEGER NOT NULL REFERENCES users(id),
      order_id INTEGER NOT NULL REFERENCES orders(id),
      UNIQUE (coupon_id, user_id)
    );
    CREATE TABLE payments (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id),
      order_id INTEGER REFERENCES orders(id),
      kind TEXT NOT NULL CHECK (kind IN ('charge','refund')),
      amount_cents INTEGER NOT NULL,
      memo TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE tracking_events (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      status TEXT NOT NULL,
      note TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE return_requests (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      status TEXT NOT NULL CHECK (status IN ('requested','approved','rejected')),
      refund_cents INTEGER NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE return_lines (
      return_id INTEGER NOT NULL REFERENCES return_requests(id),
      order_line_id INTEGER NOT NULL REFERENCES order_lines(id),
      quantity INTEGER NOT NULL CHECK (quantity > 0)
    );
    CREATE TABLE outbox (
      id INTEGER PRIMARY KEY,
      to_email TEXT NOT NULL,
      subject TEXT NOT NULL,
      body TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
  `,
];

export function openDb(
  path: string = process.env.STORE_DB ?? "data/store.db",
): Db {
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
  let version =
    one<{ v: number | null }>(
      db,
      "SELECT MAX(version) AS v FROM schema_migrations",
    )?.v ?? 0;
  for (; version < MIGRATIONS.length; version++) {
    const sql = MIGRATIONS[version];
    transaction(db, () => {
      db.exec(sql);
      run(
        db,
        "INSERT INTO schema_migrations (version) VALUES (?)",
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

export function one<T>(db: Db, sql: string, ...params: Param[]): T | undefined {
  return db.prepare(sql).get(...params) as unknown as T | undefined;
}

export function all<T>(db: Db, sql: string, ...params: Param[]): T[] {
  return db.prepare(sql).all(...params) as unknown as T[];
}

export function run(
  db: Db,
  sql: string,
  ...params: Param[]
): { changes: number; id: number } {
  const result = db.prepare(sql).run(...params);
  return {
    changes: Number(result.changes),
    id: Number(result.lastInsertRowid),
  };
}

let shared: Db | undefined;
export function getDb(): Db {
  shared ??= openDb();
  return shared;
}
