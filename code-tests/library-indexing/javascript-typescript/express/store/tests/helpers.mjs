import { openDatabase } from "../src/domain/db.js";
import { seed } from "../src/domain/seed.js";

export const PASSWORD = "04681357";

export function seededStore() {
  const db = openDatabase(":memory:");
  const { users } = seed(db, PASSWORD);
  return { db, users };
}
