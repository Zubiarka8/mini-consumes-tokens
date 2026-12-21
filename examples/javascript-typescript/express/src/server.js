import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { createApp } from "./app.js";
import { openDatabase } from "./domain/db.js";
import { seed } from "./domain/seed.js";

const root = fileURLToPath(new URL("..", import.meta.url));
const db = openDatabase(process.env.STORE_DB ?? join(root, "data", "store.db"));
const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { password: { type: "string" }, port: { type: "string" } },
});

if (positionals[0] === "seed") {
  const { password, users } = seed(db, values.password);
  console.log(
    `Seeded the catalog and users: ${Object.values(users)
      .map((user) => user.email)
      .join(", ")}`,
  );
  if (!values.password && !process.env.STORE_DEMO_PASSWORD)
    console.log(`Generated demo password (shown once): ${password}`);
} else {
  const port = Number(values.port ?? process.env.PORT ?? 3000);
  createApp(db).listen(port, "127.0.0.1", () =>
    console.log(`Storefront on http://localhost:${port}`),
  );
}
