import { rmSync } from "node:fs";
import { openDatabase } from "../server/lib/db.ts";
import { seedStore } from "../server/lib/seed.ts";

// Usage: npm run seed -- [--password <value>]   (or STORE_SEED_PASSWORD).
// Recreates the database from scratch.
const flag = process.argv.indexOf("--password");
const password =
  flag >= 0
    ? (process.argv[flag + 1] ?? "")
    : (process.env.STORE_SEED_PASSWORD ?? "");
const path = process.env.STORE_DB_PATH ?? ".data/store.sqlite";
for (const suffix of ["", "-wal", "-shm"])
  rmSync(`${path}${suffix}`, { force: true });
const passwords = seedStore(openDatabase(path), password);
console.log(`Seeded ${path}.`);
if (!password) {
  console.log("Generated passwords (shown once):");
  for (const [email, value] of Object.entries(passwords))
    console.log(`  ${email}  ${value}`);
}
