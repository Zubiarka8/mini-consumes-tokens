import { randomBytes, scryptSync, timingSafeEqual } from "node:crypto";
import { nowIso, transaction } from "./db.js";
import {
  AuthRequired,
  Conflict,
  NotFound,
  PermissionDenied,
  ValidationError,
} from "./errors.js";
import {
  ADDRESS_FIELDS,
  nameError,
  validateAddress,
  validateLogin,
  validateRegistration,
} from "../shared/validation.js";

export const ROLES = ["customer", "support", "manager"];
const SESSION_DAYS = 14;

export function hashPassword(password, salt = randomBytes(16).toString("hex")) {
  return `${salt}:${scryptSync(password, salt, 32).toString("hex")}`;
}

function passwordMatches(password, stored) {
  const [salt, hash] = stored.split(":");
  const candidate = Buffer.from(
    hashPassword(password, salt).split(":")[1],
    "hex",
  );
  return timingSafeEqual(candidate, Buffer.from(hash, "hex"));
}

export function publicUser(row) {
  return (
    row && { id: row.id, email: row.email, name: row.name, role: row.role }
  );
}

export function registerUser(
  db,
  { email = "", name = "", password = "" },
  role = "customer",
) {
  const errors = validateRegistration({ email, name, password });
  if (!ROLES.includes(role)) errors.role = "Unknown role.";
  if (Object.keys(errors).length)
    throw new ValidationError("Please fix the highlighted fields.", errors);
  if (db.prepare("SELECT 1 FROM users WHERE email = ?").get(email.trim())) {
    throw new Conflict("An account with this email already exists.", {
      email: "An account with this email already exists. Log in instead.",
    });
  }
  const { lastInsertRowid } = db
    .prepare(
      `
        INSERT INTO users (email, name, password_hash, role, created_at)
        VALUES (?, ?, ?, ?, ?)
      `,
    )
    .run(
      email.trim().toLowerCase(),
      name.trim(),
      hashPassword(password),
      role,
      nowIso(),
    );
  return getUser(db, Number(lastInsertRowid));
}

export function getUser(db, id) {
  return publicUser(db.prepare("SELECT * FROM users WHERE id = ?").get(id));
}

export function authenticate(db, email = "", password = "") {
  // Format errors only describe the input, never whether an account exists.
  const errors = validateLogin({ email, password });
  if (Object.keys(errors).length)
    throw new ValidationError("Please fix the highlighted fields.", errors);
  const row = db
    .prepare("SELECT * FROM users WHERE email = ?")
    .get(email.trim());
  if (!row || !passwordMatches(password, row.password_hash)) {
    throw new ValidationError("Email or password is incorrect.");
  }
  return publicUser(row);
}

export function createSession(db, userId, now = new Date()) {
  const token = randomBytes(24).toString("base64url");
  const expires = new Date(now.getTime() + SESSION_DAYS * 86_400_000);
  db.prepare(
    "INSERT INTO sessions (token, user_id, expires_at) VALUES (?, ?, ?)",
  ).run(token, userId, nowIso(expires));
  return token;
}

export function userForSession(db, token, now = new Date()) {
  if (!token) return null;
  const row = db
    .prepare(
      `
        SELECT users.*
        FROM sessions
        JOIN users ON users.id = sessions.user_id
        WHERE token = ?
      ` + "AND expires_at > ?",
    )
    .get(token, nowIso(now));
  return publicUser(row);
}

export function destroySession(db, token) {
  db.prepare("DELETE FROM sessions WHERE token = ?").run(token ?? "");
}

export function requireUser(user) {
  if (!user) throw new AuthRequired();
  return user;
}

export function requireRole(user, ...roles) {
  requireUser(user);
  if (!roles.includes(user.role)) throw new PermissionDenied();
  return user;
}

export function isStaff(user) {
  return user?.role === "support" || user?.role === "manager";
}

export function updateProfile(db, user, { name = "" }) {
  requireUser(user);
  if (nameError(name))
    throw new ValidationError("Please fix the highlighted fields.", {
      name: nameError(name),
    });
  db.prepare("UPDATE users SET name = ? WHERE id = ?").run(
    name.trim(),
    user.id,
  );
  return getUser(db, user.id);
}

export function listAddresses(db, user) {
  requireUser(user);
  return db
    .prepare(
      `
        SELECT *
        FROM addresses
        WHERE user_id = ?
        ORDER BY is_default DESC,
          id
      `,
    )
    .all(user.id);
}

export function saveAddress(db, user, input, addressId = null) {
  requireUser(user);
  const fields = ADDRESS_FIELDS;
  const errors = validateAddress(input);
  if (Object.keys(errors).length)
    throw new ValidationError("Please fix the highlighted fields.", errors);
  const values = fields.map((field) => String(input[field]).trim());
  return transaction(db, () => {
    const isFirst = !db
      .prepare("SELECT 1 FROM addresses WHERE user_id = ?")
      .get(user.id);
    const makeDefault = isFirst || Boolean(input.is_default);
    if (makeDefault)
      db.prepare("UPDATE addresses SET is_default = 0 WHERE user_id = ?").run(
        user.id,
      );
    if (addressId) {
      ownedAddress(db, user, addressId);
      db.prepare(
        `
          UPDATE addresses
          SET ${fields
            .map((field) => `${field} = ?`)
            .join(", ")}, is_default = MAX(is_default, ?)
                  WHERE id = ?`,
      ).run(...values, makeDefault ? 1 : 0, addressId);
      return ownedAddress(db, user, addressId);
    }
    const { lastInsertRowid } = db
      .prepare(
        `
          INSERT INTO addresses (user_id, ${fields.join(", ")}, is_default)
          VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        `,
      )
      .run(user.id, ...values, makeDefault ? 1 : 0);
    return ownedAddress(db, user, Number(lastInsertRowid));
  });
}

export function deleteAddress(db, user, addressId) {
  const address = ownedAddress(db, user, addressId);
  transaction(db, () => {
    db.prepare("DELETE FROM addresses WHERE id = ?").run(address.id);
    // Keep exactly one default while the customer has any address left.
    if (address.is_default) {
      db.prepare(
        `
          UPDATE addresses
          SET is_default = 1
          WHERE id = (SELECT MIN(id) FROM addresses WHERE user_id = ?)
        `,
      ).run(user.id);
    }
  });
}

export function ownedAddress(db, user, addressId) {
  requireUser(user);
  const address = db
    .prepare("SELECT * FROM addresses WHERE id = ? AND user_id = ?")
    .get(addressId, user.id);
  if (!address) throw new NotFound("Address not found.");
  return address;
}
