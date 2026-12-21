import { parseArgs } from "node:util";
import { openDatabase } from "../src/lib/db.ts";
import { seedStore } from "../src/lib/seed.ts";

const { values } = parseArgs({ options: { password: { type: "string" } } });
const password = seedStore(openDatabase(), values.password);
if (!values.password && !process.env.STORE_DEMO_PASSWORD)
  console.log(`Generated demo password (shown once): ${password}`);
console.log(
  "Seeded 12 products, 4 users, 2 plans, 4 coupons and 1 delivered order.",
);
