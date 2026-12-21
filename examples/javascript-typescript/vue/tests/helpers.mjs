import { openDatabase } from "../server/db.js";
import { seed } from "../server/seed.js";

export const PASSWORD = "04681357";

export function seededStore() {
  const db = openDatabase(":memory:");
  const { users } = seed(db, PASSWORD);
  return { db, users };
}
