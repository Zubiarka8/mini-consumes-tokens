import { randomBytes, scryptSync, timingSafeEqual } from "node:crypto";
import { insertId, transaction, type Database } from "./db.ts";
import { NotFoundError, ValidationError } from "./errors.ts";
import type { Address, Role, User } from "./types.ts";

export const SESSION_DAYS = 14;
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export function hashPassword(
  password: string,
  salt: string = randomBytes(16).toString("hex"),
): string {
  return `${salt}:${scryptSync(password, salt, 32).toString("hex")}`;
}

export function verifyPassword(password: string, stored: string): boolean {
  const [salt, hash] = stored.split(":");
  const expected = Buffer.from(hash, "hex");
  return timingSafeEqual(expected, scryptSync(password, salt, expected.length));
}

export function registerUser(
  db: Database,
  email: string,
  name: string,
  password: string,
  role: Role = "customer",
): User {
  email = email.trim().toLowerCase();
  if (!EMAIL.test(email))
    throw new ValidationError("Enter a valid email address.");
  if (name.trim().length < 2) throw new ValidationError("Enter your name.");
  if (password.length < 8)
    throw new ValidationError("Passwords need at least 8 characters.");
  if (db.prepare("SELECT 1 FROM users WHERE email = ?").get(email))
    throw new ValidationError("That email is already registered.");
  const id = insertId(
    db
      .prepare(
        `
          INSERT INTO users (email, name, password_hash, role)
          VALUES (?, ?, ?, ?)
        `,
      )
      .run(email, name.trim(), hashPassword(password), role),
  );
  return { id, email, name: name.trim(), role };
}

export function authenticate(
  db: Database,
  email: string,
  password: string,
): User | null {
  const row = db
    .prepare(
      `
        SELECT id,
          email,
          name,
          role,
          password_hash
        FROM users
        WHERE email = ?
      `,
    )
    .get(email.trim()) as (User & { password_hash: string }) | undefined;
  if (!row || !verifyPassword(password, row.password_hash)) return null;
  return { id: row.id, email: row.email, name: row.name, role: row.role };
}

export function createSession(
  db: Database,
  userId: number,
  now: Date = new Date(),
): string {
  const token = randomBytes(32).toString("hex");
  const expires = new Date(
    now.getTime() + SESSION_DAYS * 86_400_000,
  ).toISOString();
  db.prepare(
    "INSERT INTO sessions (token, user_id, expires_at) VALUES (?, ?, ?)",
  ).run(token, userId, expires);
  return token;
}

export function userForSession(
  db: Database,
  token: string,
  now: Date = new Date(),
): User | null {
  const row = db
    .prepare(
      `
        SELECT u.id,
          u.email,
          u.name,
          u.role
        FROM sessions s
        JOIN users u ON u.id = s.user_id
        WHERE s.token = ? AND s.expires_at > ?
      `,
    )
    .get(token, now.toISOString()) as User | undefined;
  return row ? { ...row } : null;
}

export function endSession(db: Database, token: string): void {
  db.prepare("DELETE FROM sessions WHERE token = ?").run(token);
}

export function updateProfile(db: Database, user: User, name: string): User {
  if (name.trim().length < 2) throw new ValidationError("Enter your name.");
  db.prepare("UPDATE users SET name = ? WHERE id = ?").run(
    name.trim(),
    user.id,
  );
  return { ...user, name: name.trim() };
}

export function listAddresses(db: Database, userId: number): Address[] {
  return (
    db
      .prepare(
        `
          SELECT id,
            label,
            line1,
            city,
            postal_code AS postalCode,
            country,
            is_default AS isDefault
          FROM addresses
          WHERE user_id = ?
          ORDER BY is_default DESC,
            id
        `,
      )
      .all(userId) as unknown as Address[]
  ).map((row) => ({ ...row, isDefault: Boolean(row.isDefault) }));
}

export function addAddress(
  db: Database,
  userId: number,
  input: Omit<Address, "id" | "isDefault">,
  makeDefault: boolean = false,
): number {
  for (const [field, value] of Object.entries(input)) {
    if (!value.trim())
      throw new ValidationError(`The ${field} field is required.`);
  }
  return transaction(db, () => {
    const first = !db
      .prepare("SELECT 1 FROM addresses WHERE user_id = ?")
      .get(userId);
    const id = insertId(
      db
        .prepare(
          `
            INSERT INTO addresses (user_id, label, line1, city, postal_code, country)
            VALUES (?,
          ` + "?, ?, ?, ?, ?)",
        )
        .run(
          userId,
          input.label,
          input.line1,
          input.city,
          input.postalCode,
          input.country.toUpperCase(),
        ),
    );
    if (first || makeDefault) markDefault(db, userId, id);
    return id;
  });
}

export function setDefaultAddress(
  db: Database,
  userId: number,
  addressId: number,
): void {
  transaction(db, () => markDefault(db, userId, addressId));
}

function markDefault(db: Database, userId: number, addressId: number): void {
  if (
    !db
      .prepare("SELECT 1 FROM addresses WHERE id = ? AND user_id = ?")
      .get(addressId, userId)
  )
    throw new NotFoundError("Address not found.");
  db.prepare("UPDATE addresses SET is_default = 0 WHERE user_id = ?").run(
    userId,
  );
  db.prepare("UPDATE addresses SET is_default = 1 WHERE id = ?").run(addressId);
}

export function formatAddress(address: Address): string {
  return `${address.line1}, ${address.postalCode} ${address.city}, ${address.country}`;
}
