import { randomBytes } from "node:crypto";
import { openDb } from "../lib/db.ts";
import { SEED_USERS, seed } from "../lib/seed.ts";

// Usage: node scripts/seed.ts [password]   (or STORE_SEED_PASSWORD=...)
const given = process.argv[2] ?? process.env.STORE_SEED_PASSWORD;
const password = given ?? randomBytes(9).toString("base64url");
const db = openDb();
seed(db, password);
console.log(
  `Seeded ${process.env.STORE_DB ?? "data/store.db"} ` +
    `with ${SEED_USERS.length} users: ` +
    `${SEED_USERS.map((user) => user.email).join(", ")}.`,
);
if (!given)
  console.log(
    `Generated password for every seed user (shown once): ${password}`,
  );
