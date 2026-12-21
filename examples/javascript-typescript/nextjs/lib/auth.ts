import { randomBytes, scryptSync, timingSafeEqual } from "node:crypto";
import { AuthError, ValidationError } from "./errors.ts";
import { one, run, type Db } from "./db.ts";

export type Role = "customer" | "support" | "manager";
export interface User {
  id: number;
  email: string;
  name: string;
  role: Role;
  plan_id: number | null;
  member_until: string | null;
}

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const USER_COLUMNS = "id, email, name, role, plan_id, member_until";

export function hashPassword(
  password: string,
  salt: string = randomBytes(16).toString("hex"),
): string {
  return `${salt}:${scryptSync(password, salt, 32).toString("hex")}`;
}

export function verifyPassword(password: string, stored: string): boolean {
  const [salt, hash] = stored.split(":");
  const expected = Buffer.from(hash, "hex");
  return timingSafeEqual(scryptSync(password, salt, expected.length), expected);
}

export function register(
  db: Db,
  input: { email: string; name: string; password: string },
  role: Role = "customer",
): User {
  const email = input.email.trim().toLowerCase();
  const name = input.name.trim();
  if (!EMAIL.test(email))
    throw new ValidationError("Enter a valid email address.");
  if (!name) throw new ValidationError("Enter your name.");
  if (input.password.length < 8)
    throw new ValidationError("Use a password of at least 8 characters.");
  if (one(db, "SELECT id FROM users WHERE email = ?", email))
    throw new ValidationError("An account with this email already exists.");
  const { id } = run(
    db,
    "INSERT INTO users (email, name, password_hash, role) VALUES (?, ?, ?, ?)",
    email,
    name,
    hashPassword(input.password),
    role,
  );
  return userById(db, id)!;
}

export function login(
  db: Db,
  email: string,
  password: string,
): { token: string; user: User } {
  const row = one<User & { password_hash: string }>(
    db,
    "SELECT * FROM users WHERE email = ?",
    email.trim().toLowerCase(),
  );
  if (!row || !verifyPassword(password, row.password_hash))
    throw new AuthError("Email or password is incorrect.");
  const token = randomBytes(32).toString("hex");
  run(
    db,
    "INSERT INTO sessions (token, user_id, created_at) VALUES (?, ?, ?)",
    token,
    row.id,
    new Date().toISOString(),
  );
  return { token, user: userById(db, row.id)! };
}

export function logout(db: Db, token: string): void {
  run(db, "DELETE FROM sessions WHERE token = ?", token);
}

export function userById(db: Db, id: number): User | undefined {
  return one<User>(db, `SELECT ${USER_COLUMNS} FROM users WHERE id = ?`, id);
}

export function userForToken(db: Db, token: string): User | undefined {
  return one<User>(
    db,
    `SELECT ${USER_COLUMNS.replace(/(\w+)/g, "u.$1")}
      FROM sessions s
      JOIN users u ON u.id = s.user_id
      WHERE s.token = ?`,
    token,
  );
}

export function isMember(
  user: User | null | undefined,
  now: Date = new Date(),
): boolean {
  return Boolean(
    user?.plan_id && user.member_until && user.member_until > now.toISOString(),
  );
}

export function isStaff(user: User | null | undefined): boolean {
  return user?.role === "support" || user?.role === "manager";
}

export function updateProfile(db: Db, userId: number, name: string): void {
  if (!name.trim()) throw new ValidationError("Enter your name.");
  run(db, "UPDATE users SET name = ? WHERE id = ?", name.trim(), userId);
}
