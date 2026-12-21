import { randomBytes, scryptSync, timingSafeEqual } from "node:crypto";
import type { Db } from "./db.ts";
import { transaction } from "./db.ts";
import {
  nameError,
  passwordError,
  validateAddress,
  validateLogin,
  validateRegistration,
} from "../../shared/validation.ts";
import {
  ForbiddenError,
  NotFoundError,
  rejectInvalid,
  StoreError,
} from "./errors.ts";

export type Role = "customer" | "support" | "manager";

export interface User {
  id: number;
  email: string;
  name: string;
  role: Role;
  plan_code: string | null;
}

export interface Address {
  id: number;
  line1: string;
  city: string;
  postal_code: string;
  country: string;
  is_default: number;
}

const USER_COLUMNS = "id, email, name, role, plan_code";

export function hashPassword(
  password: string,
  salt = randomBytes(16).toString("hex"),
): string {
  return `${salt}:${scryptSync(password, salt, 32).toString("hex")}`;
}

export function verifyPassword(password: string, stored: string): boolean {
  const [salt, hash] = stored.split(":");
  const candidate = scryptSync(password, salt, 32);
  return (
    candidate.length === Buffer.from(hash, "hex").length &&
    timingSafeEqual(candidate, Buffer.from(hash, "hex"))
  );
}

export function registerUser(
  db: Db,
  input: {
    email?: unknown;
    name?: unknown;
    password?: unknown;
    password_confirm?: unknown;
  },
  role: Role = "customer",
): User {
  rejectInvalid(validateRegistration(input));
  const email = String(input.email).trim().toLowerCase();
  const name = String(input.name).trim();
  const password = String(input.password);
  if (db.prepare("SELECT 1 FROM users WHERE email = ?").get(email)) {
    throw new StoreError(
      "An account with this email already exists",
      409,
      "email",
    );
  }
  const result = db
    .prepare(
      "INSERT INTO users (email, name, role, password_hash) VALUES (?, ?, ?, ?)",
    )
    .run(email, name, role, hashPassword(password));
  return getUser(db, Number(result.lastInsertRowid));
}

export function validatePassword(password: unknown): string {
  rejectInvalid(
    passwordError(password) ? { password: passwordError(password) } : {},
  );
  return password as string;
}

export function getUser(db: Db, id: number): User {
  const user = db
    .prepare(`SELECT ${USER_COLUMNS} FROM users WHERE id = ?`)
    .get(id) as User | undefined;
  if (!user) throw new NotFoundError("User");
  return user;
}

// Format problems are field errors; an unknown account or a wrong password share one generic 401.
export function login(
  db: Db,
  email: string,
  password: string,
): { user: User; token: string } {
  rejectInvalid(validateLogin({ email, password }));
  const row = db
    .prepare(`SELECT ${USER_COLUMNS}, password_hash FROM users WHERE email = ?`)
    .get(
      String(email ?? "")
        .trim()
        .toLowerCase(),
    ) as (User & { password_hash: string }) | undefined;
  if (!row || !verifyPassword(String(password ?? ""), row.password_hash)) {
    throw new StoreError("Email or password is incorrect.", 401);
  }
  const token = randomBytes(24).toString("hex");
  db.prepare("INSERT INTO sessions (token, user_id) VALUES (?, ?)").run(
    token,
    row.id,
  );
  return { user: getUser(db, row.id), token };
}

export function logout(db: Db, token: string): void {
  db.prepare("DELETE FROM sessions WHERE token = ?").run(token);
}

export function userForSession(db: Db, token: string | undefined): User | null {
  if (!token) return null;
  const user = db
    .prepare(
      `SELECT ${USER_COLUMNS} FROM users WHERE id = (SELECT user_id FROM sessions WHERE token = ?)`,
    )
    .get(token);
  return (user as User | undefined) ?? null;
}

export function requireRole(user: User | null, roles: Role[] = []): User {
  if (!user) throw new StoreError("Log in to continue", 401);
  if (roles.length && !roles.includes(user.role))
    throw new ForbiddenError("Your role cannot do this");
  return user;
}

export function updateProfile(db: Db, user: User, name: unknown): User {
  rejectInvalid(nameError(name) ? { name: nameError(name) } : {});
  const trimmed = String(name).trim();
  db.prepare("UPDATE users SET name = ? WHERE id = ?").run(trimmed, user.id);
  return getUser(db, user.id);
}

export function listAddresses(db: Db, userId: number): Address[] {
  return db
    .prepare(
      `SELECT id, line1, city, postal_code, country, is_default
        FROM addresses
        WHERE user_id = ?
        ORDER BY id`,
    )
    .all(userId) as unknown as Address[];
}

export function addAddress(
  db: Db,
  userId: number,
  input: Partial<Address>,
  makeDefault = false,
): Address {
  rejectInvalid(validateAddress(input as Record<string, unknown>));
  const fields = ["line1", "city", "postal_code", "country"].map((key) =>
    String(input[key as keyof Address]).trim(),
  );
  return transaction(db, () => {
    const first = listAddresses(db, userId).length === 0;
    if (makeDefault && !first)
      db.prepare("UPDATE addresses SET is_default = 0 WHERE user_id = ?").run(
        userId,
      );
    const result = db
      .prepare(
        `INSERT INTO addresses (user_id, line1, city, postal_code, country, is_default)
          VALUES (?, ?, ?, ?, ?, ?)`,
      )
      .run(userId, ...fields, first || makeDefault ? 1 : 0);
    return listAddresses(db, userId).find(
      (address) => address.id === Number(result.lastInsertRowid),
    ) as Address;
  });
}

export function setDefaultAddress(
  db: Db,
  userId: number,
  addressId: number,
): void {
  transaction(db, () => {
    if (
      !db
        .prepare("SELECT 1 FROM addresses WHERE id = ? AND user_id = ?")
        .get(addressId, userId)
    )
      throw new NotFoundError("Address");
    db.prepare("UPDATE addresses SET is_default = 0 WHERE user_id = ?").run(
      userId,
    );
    db.prepare("UPDATE addresses SET is_default = 1 WHERE id = ?").run(
      addressId,
    );
  });
}

export function formatAddress(address: Address): string {
  return `${address.line1}, ${address.postal_code} ${address.city}, ${address.country}`;
}
