// Usage: npm run seed -- [password]   (or STORE_SEED_PASSWORD). Recreates the
// database file from scratch.
import { randomBytes } from "node:crypto";
import { rmSync } from "node:fs";
import { DEFAULT_DB_PATH, openDatabase } from "../src/lib/server/db.js";
import { SEED_USERS, seed } from "../src/lib/server/seed.js";

const given = process.argv[2] ?? process.env.STORE_SEED_PASSWORD;
const password = given ?? randomBytes(9).toString("base64url");
for (const suffix of ["", "-wal", "-shm"])
  rmSync(`${DEFAULT_DB_PATH}${suffix}`, { force: true });
const { orderId } = seed(openDatabase(DEFAULT_DB_PATH), password);
console.log(
  `Seeded ${DEFAULT_DB_PATH}: 12 products, ` +
    `${SEED_USERS.length} users, delivered order #${orderId}.`,
);
console.log(
  `Users: ${SEED_USERS.map(([email, , role]) => `${email} (${role})`).join(", ")}`,
);
if (!given)
  console.log(
    `Generated password for every seed user (shown once): ${password}`,
  );
