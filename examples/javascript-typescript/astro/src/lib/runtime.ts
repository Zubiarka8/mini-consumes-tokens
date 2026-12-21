import { openDatabase } from "./db.ts";

// One connection per server process; node:sqlite is synchronous, so requests never interleave
// inside a transaction.
export const db = openDatabase();
