import { DatabaseSync } from "node:sqlite";

export type Database = DatabaseSync;
export type Row = Record<string, any>;

/** Raised for any rejected request; the HTTP layer turns it into a JSON error with this status. */
export class HttpError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

// Ordered and append-only: a deployed database replays only the versions it has not seen.
const MIGRATIONS: string[] = [
  `
    CREATE TABLE users (
      id INTEGER PRIMARY KEY,
      email TEXT NOT NULL UNIQUE COLLATE NOCASE,
      name TEXT NOT NULL,
      password_hash TEXT NOT NULL,
      role TEXT NOT NULL CHECK (role IN ('customer', 'support', 'manager'))
    );

    CREATE TABLE sessions (
      token TEXT PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
      expires_at TEXT NOT NULL
    );

    CREATE TABLE addresses (
      id INTEGER PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
      label TEXT NOT NULL,
      full_name TEXT NOT NULL,
      line1 TEXT NOT NULL,
      city TEXT NOT NULL,
      postal_code TEXT NOT NULL,
      country TEXT NOT NULL,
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
      price_cents INTEGER NOT NULL CHECK (price_cents > 0),
      stock INTEGER NOT NULL CHECK (stock >= 0),
      members_only INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE product_images (
      product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
      position INTEGER NOT NULL,
      path TEXT NOT NULL,
      alt TEXT NOT NULL,
      credit TEXT NOT NULL,
      PRIMARY KEY (product_id, position)
    );

    CREATE TABLE stock_movements (
      id INTEGER PRIMARY KEY,
      product_id INTEGER NOT NULL REFERENCES products(id),
      delta INTEGER NOT NULL,
      reason TEXT NOT NULL CHECK (reason IN ('sale', 'cancellation', 'return', 'restock')),
      reference TEXT NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE favorites (
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
      PRIMARY KEY (user_id, product_id)
    );

    CREATE TABLE carts (
      id INTEGER PRIMARY KEY,
      token TEXT UNIQUE,
      user_id INTEGER UNIQUE REFERENCES users(id)
    );

    CREATE TABLE cart_items (
      cart_id INTEGER NOT NULL REFERENCES carts(id) ON DELETE CASCADE,
      product_id INTEGER NOT NULL REFERENCES products(id),
      quantity INTEGER NOT NULL CHECK (quantity > 0),
      PRIMARY KEY (cart_id, product_id)
    );

    CREATE TABLE plans (
      code TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      fee_cents INTEGER NOT NULL,
      discount_percent INTEGER NOT NULL,
      free_shipping INTEGER NOT NULL
    );

    CREATE TABLE memberships (
      user_id INTEGER PRIMARY KEY REFERENCES users(id),
      plan_code TEXT NOT NULL REFERENCES plans(code),
      started_at TEXT NOT NULL,
      expires_at TEXT NOT NULL,
      payment_reference TEXT NOT NULL
    );

    CREATE TABLE coupons (
      code TEXT PRIMARY KEY,
      kind TEXT NOT NULL CHECK (kind IN ('percent', 'fixed')),
      value INTEGER NOT NULL,
      min_subtotal_cents INTEGER NOT NULL,
      members_only INTEGER NOT NULL,
      valid_from TEXT NOT NULL,
      valid_until TEXT NOT NULL,
      usage_limit INTEGER,
      used_count INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE return_policies (
      version INTEGER PRIMARY KEY,
      window_days INTEGER NOT NULL,
      restocking_fee_percent INTEGER NOT NULL,
      is_active INTEGER NOT NULL,
      summary TEXT NOT NULL
    );

    CREATE TABLE orders (
      id INTEGER PRIMARY KEY,
      number TEXT NOT NULL UNIQUE,
      user_id INTEGER NOT NULL REFERENCES users(id),
      status TEXT NOT NULL CHECK (status IN ('placed', 'cancelled', 'delivered')),
      subtotal_cents INTEGER NOT NULL,
      discount_cents INTEGER NOT NULL,
      shipping_cents INTEGER NOT NULL,
      total_cents INTEGER NOT NULL,
      refunded_cents INTEGER NOT NULL DEFAULT 0,
      coupon_code TEXT,
      policy_version INTEGER NOT NULL,
      address TEXT NOT NULL,
      idempotency_key TEXT NOT NULL,
      created_at TEXT NOT NULL,
      UNIQUE (user_id, idempotency_key)
    );

    CREATE TABLE coupon_redemptions (
      coupon_code TEXT NOT NULL REFERENCES coupons(code),
      user_id INTEGER NOT NULL REFERENCES users(id),
      order_id INTEGER NOT NULL REFERENCES orders(id),
      UNIQUE (coupon_code, user_id)
    );

    CREATE TABLE order_lines (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      product_id INTEGER NOT NULL,
      product_name TEXT NOT NULL,
      unit_price_cents INTEGER NOT NULL,
      quantity INTEGER NOT NULL,
      returned_quantity INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE payments (
      id INTEGER PRIMARY KEY,
      order_id INTEGER NOT NULL REFERENCES orders(id),
      kind TEXT NOT NULL CHECK (kind IN ('charge', 'refund')),
      amount_cents INTEGER NOT NULL,
      reference TEXT NOT NULL
    );

    CREATE TABLE shipments (
      order_id INTEGER PRIMARY KEY REFERENCES orders(id),
      status TEXT NOT NULL,
      tracking_number TEXT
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
      policy_version INTEGER NOT NULL,
      reason TEXT NOT NULL,
      status TEXT NOT NULL CHECK (status IN ('requested', 'refunded', 'rejected')),
      refund_cents INTEGER
    );

    CREATE TABLE return_lines (
      request_id INTEGER NOT NULL REFERENCES return_requests(id),
      order_line_id INTEGER NOT NULL REFERENCES order_lines(id),
      quantity INTEGER NOT NULL CHECK (quantity > 0)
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

export function openDatabase(path = ":memory:"): Database {
  const db = new DatabaseSync(path);
  db.exec(
    "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;",
  );
  migrate(db);
  return db;
}

export function migrate(db: Database): number {
  db.exec(
    `
      CREATE TABLE IF NOT EXISTS schema_migrations (
        version INTEGER PRIMARY KEY
      )
    `,
  );
  const applied =
    (db.prepare("SELECT MAX(version) AS v FROM schema_migrations").get() as Row)
      .v ?? 0;
  MIGRATIONS.slice(applied).forEach((sql, index) =>
    transaction(db, () => {
      db.exec(sql);
      db.prepare("INSERT INTO schema_migrations (version) VALUES (?)").run(
        applied + index + 1,
      );
    }),
  );
  return MIGRATIONS.length;
}

const depth = new WeakMap<Database, number>();

/** Runs `work` atomically; nested calls join the outer transaction. */
export function transaction<T>(db: Database, work: () => T): T {
  const level = depth.get(db) ?? 0;
  // BEGIN IMMEDIATE takes SQLite's write lock up front, so stock reads cannot race a concurrent
  // checkout.
  if (level === 0) db.exec("BEGIN IMMEDIATE");
  depth.set(db, level + 1);
  try {
    const result = work();
    if (level === 0) db.exec("COMMIT");
    return result;
  } catch (error) {
    if (level === 0) db.exec("ROLLBACK");
    throw error;
  } finally {
    depth.set(db, level);
  }
}

export function one(
  db: Database,
  sql: string,
  ...params: any[]
): Row | undefined {
  return db.prepare(sql).get(...params) as Row | undefined;
}

export function all(db: Database, sql: string, ...params: any[]): Row[] {
  return db.prepare(sql).all(...params) as Row[];
}

export function run(db: Database, sql: string, ...params: any[]): number {
  return Number(db.prepare(sql).run(...params).lastInsertRowid);
}

export const iso = (at: Date): string => at.toISOString();
