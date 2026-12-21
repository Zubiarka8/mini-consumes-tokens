import { randomBytes, scryptSync, timingSafeEqual } from "node:crypto";
import { insert, transaction } from "./db.js";
import { NotFoundError, ValidationError } from "./errors.js";

/** @typedef {{ id: number, email: string, name: string, role: 'customer' |
 * 'support' | 'manager', plan: string | null }} User
 */

export const SESSION_DAYS = 14;
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export function hashPassword(password, salt = randomBytes(16).toString("hex")) {
  return `${salt}:${scryptSync(password, salt, 32).toString("hex")}`;
}

export function verifyPassword(password, stored) {
  const [salt, hash] = stored.split(":");
  return timingSafeEqual(
    Buffer.from(hash, "hex"),
    scryptSync(password, salt, 32),
  );
}

/** @returns {number} the new user id */
export function register(
  db,
  { email = "", name = "", password = "" },
  role = "customer",
  at = new Date(),
) {
  const cleanEmail = String(email).trim().toLowerCase();
  const cleanName = String(name).trim();
  /** @type {Record<string, string>} */
  const fields = {};
  if (!EMAIL_PATTERN.test(cleanEmail))
    fields.email = "Enter a valid email address.";
  else if (db.prepare("SELECT 1 FROM users WHERE email = ?").get(cleanEmail))
    fields.email = "An account with this email already exists.";
  if (!cleanName) fields.name = "Enter your name.";
  if (String(password).length < 8)
    fields.password = "Use at least 8 characters.";
  if (Object.keys(fields).length)
    throw new ValidationError("Check the highlighted fields.", fields);
  return insert(
    db,
    "INSERT INTO users (email, name, password_hash, role, created_at) VALUES (?, ?, ?, ?, ?)",
    cleanEmail,
    cleanName,
    hashPassword(String(password)),
    role,
    at.toISOString(),
  );
}

/** @returns {User | null} */
export function getUser(db, userId) {
  const row = db
    .prepare(
      `SELECT u.id, u.email, u.name, u.role, p.code AS plan FROM users u
    LEFT
      JOIN memberships m ON m.user_id = u.id
      LEFT
      JOIN plans p ON p.id = m.plan_id
      WHERE u.id = ?`,
    )
    .get(userId);
  return row ? { ...row } : null;
}

/** @returns {User | null} */
export function authenticate(db, email, password) {
  const row = db
    .prepare("SELECT id, password_hash FROM users WHERE email = ?")
    .get(String(email ?? "").trim());
  if (!row || !verifyPassword(String(password ?? ""), row.password_hash))
    return null;
  return getUser(db, row.id);
}

export function createSession(db, userId, at = new Date()) {
  const token = randomBytes(24).toString("base64url");
  const expires = new Date(at.getTime() + SESSION_DAYS * 86_400_000);
  db.prepare(
    "INSERT INTO sessions (token, user_id, expires_at) VALUES (?, ?, ?)",
  ).run(token, userId, expires.toISOString());
  return token;
}

/** @returns {User | null} */
export function getSessionUser(db, token, at = new Date()) {
  if (!token) return null;
  const row = db
    .prepare("SELECT user_id FROM sessions WHERE token = ? AND expires_at > ?")
    .get(token, at.toISOString());
  return row ? getUser(db, row.user_id) : null;
}

export function deleteSession(db, token) {
  db.prepare("DELETE FROM sessions WHERE token = ?").run(token ?? "");
}

export function listAddresses(db, userId) {
  return db
    .prepare(
      "SELECT * FROM addresses WHERE user_id = ? ORDER BY is_default DESC, id",
    )
    .all(userId);
}

/** The first address becomes the default; later ones only when asked. */
export function addAddress(
  db,
  userId,
  { label = "", line1 = "", city = "", postcode = "", country = "" },
  makeDefaultNow = false,
) {
  const values = { label, line1, city, postcode, country };
  /** @type {Record<string, string>} */
  const fields = {};
  for (const [key, value] of Object.entries(values))
    if (!String(value).trim()) fields[key] = "Required.";
  if (Object.keys(fields).length)
    throw new ValidationError("Fill in every address field.", fields);
  return transaction(db, () => {
    const first = !db
      .prepare("SELECT 1 FROM addresses WHERE user_id = ?")
      .get(userId);
    const id = insert(
      db,
      `INSERT INTO addresses (user_id, label, line1, city, postcode, country)
        VALUES (?, ?, ?, ?, ?, ?)`,
      userId,
      ...Object.values(values).map((value) => String(value).trim()),
    );
    if (first || makeDefaultNow) makeDefault(db, userId, id);
    return id;
  });
}

export function makeDefault(db, userId, addressId) {
  transaction(db, () => {
    if (
      !db
        .prepare("SELECT 1 FROM addresses WHERE id = ? AND user_id = ?")
        .get(addressId, userId)
    )
      throw new NotFoundError("Address not found.");
    db.prepare("UPDATE addresses SET is_default = 0 WHERE user_id = ?").run(
      userId,
    );
    db.prepare("UPDATE addresses SET is_default = 1 WHERE id = ?").run(
      addressId,
    );
  });
}

export function formatAddress(address) {
  return (
    `${address.label}: ${address.line1}, ` +
    `${address.postcode} ${address.city}, ${address.country}`
  );
}
