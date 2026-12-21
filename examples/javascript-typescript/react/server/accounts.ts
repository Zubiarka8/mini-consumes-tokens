import { randomBytes, scryptSync, timingSafeEqual } from "node:crypto";
import {
  all,
  HttpError,
  iso,
  one,
  run,
  transaction,
  type Database,
  type Row,
} from "./db.ts";

export type Role = "customer" | "support" | "manager";
export interface User {
  id: number;
  email: string;
  name: string;
  role: Role;
}

const SESSION_DAYS = 14;
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export function hashPassword(
  password: string,
  salt = randomBytes(16).toString("hex"),
): string {
  return `${salt}:${scryptSync(password, salt, 32).toString("hex")}`;
}

export function verifyPassword(password: string, stored: string): boolean {
  const [salt, hash] = stored.split(":");
  return timingSafeEqual(
    Buffer.from(hash, "hex"),
    scryptSync(password, salt, 32),
  );
}

export function createUser(
  db: Database,
  email: string,
  name: string,
  password: string,
  role: Role = "customer",
): User {
  email = email.trim().toLowerCase();
  if (!EMAIL.test(email))
    throw new HttpError(400, "Enter a valid email address.");
  if (!name.trim()) throw new HttpError(400, "Enter your name.");
  if (password.length < 8)
    throw new HttpError(400, "Use a password of at least 8 characters.");
  if (one(db, "SELECT 1 FROM users WHERE email = ?", email))
    throw new HttpError(409, "That email is already registered.");
  const id = run(
    db,
    `
      INSERT INTO users (email, name, password_hash, role)
      VALUES (?, ?, ?, ?)
    `,
    email,
    name.trim(),
    hashPassword(password),
    role,
  );
  return { id, email, name: name.trim(), role };
}

export function authenticate(
  db: Database,
  email: string,
  password: string,
): User {
  const row = one(
    db,
    "SELECT * FROM users WHERE email = ?",
    String(email).trim().toLowerCase(),
  );
  if (!row || !verifyPassword(String(password), row.password_hash))
    throw new HttpError(401, "Wrong email or password.");
  return toUser(row);
}

export function startSession(
  db: Database,
  user: User,
  at = new Date(),
): string {
  const token = randomBytes(24).toString("base64url");
  run(
    db,
    "INSERT INTO sessions (token, user_id, expires_at) VALUES (?, ?, ?)",
    token,
    user.id,
    iso(new Date(at.getTime() + SESSION_DAYS * 86_400_000)),
  );
  return token;
}

export function endSession(db: Database, token: string): void {
  db.prepare("DELETE FROM sessions WHERE token = ?").run(token);
}

export function sessionUser(
  db: Database,
  token: string | undefined,
  at = new Date(),
): User | null {
  if (!token) return null;
  const row = one(
    db,
    `
      SELECT users.*
      FROM sessions
      JOIN users ON users.id = sessions.user_id
      WHERE token = ? AND expires_at > ?
    `,
    token,
    iso(at),
  );
  return row ? toUser(row) : null;
}

/** Guards a request: anonymous gets 401 (the UI sends it to login), the wrong role gets 403. */
export function requireUser(user: User | null, ...roles: Role[]): User {
  if (!user) throw new HttpError(401, "Log in to continue.");
  if (roles.length && !roles.includes(user.role))
    throw new HttpError(403, "You do not have access to this page.");
  return user;
}

export interface AddressInput {
  label: string;
  fullName: string;
  line1: string;
  city: string;
  postalCode: string;
  country: string;
  isDefault?: boolean;
}

export function listAddresses(db: Database, user: User): Row[] {
  return all(
    db,
    `
      SELECT *
      FROM addresses
      WHERE user_id = ?
      ORDER BY is_default DESC,
        id
    `,
    user.id,
  );
}

export function saveAddress(
  db: Database,
  user: User,
  input: AddressInput,
): Row[] {
  const fields = [
    input.label,
    input.fullName,
    input.line1,
    input.city,
    input.postalCode,
    input.country,
  ].map((v) => String(v ?? "").trim());
  if (fields.some((field) => !field))
    throw new HttpError(400, "Fill in every address field.");
  return transaction(db, () => {
    const first = !one(
      db,
      "SELECT 1 FROM addresses WHERE user_id = ?",
      user.id,
    );
    const id = run(
      db,
      `
        INSERT INTO addresses (user_id, label, full_name, line1, city, postal_code, country)
        VALUES (?, ?, ?, ?, ?, ?, ?)
      `,
      user.id,
      ...fields,
    );
    if (first || input.isDefault) setDefaultAddress(db, user, id);
    return listAddresses(db, user);
  });
}

/** Keeps exactly one default: the partial unique index rejects a second one. */
export function setDefaultAddress(
  db: Database,
  user: User,
  addressId: number,
): Row[] {
  return transaction(db, () => {
    if (
      !one(
        db,
        "SELECT 1 FROM addresses WHERE id = ? AND user_id = ?",
        addressId,
        user.id,
      )
    ) {
      throw new HttpError(404, "Address not found.");
    }
    db.prepare("UPDATE addresses SET is_default = 0 WHERE user_id = ?").run(
      user.id,
    );
    db.prepare("UPDATE addresses SET is_default = 1 WHERE id = ?").run(
      addressId,
    );
    return listAddresses(db, user);
  });
}

function toUser(row: Row): User {
  return { id: row.id, email: row.email, name: row.name, role: row.role };
}
