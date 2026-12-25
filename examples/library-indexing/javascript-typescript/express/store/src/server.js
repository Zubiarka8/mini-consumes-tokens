import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { createApp } from "./app.js";
import { loadConfig } from "./config.js";
import { openDatabase } from "./domain/db.js";
import { seed } from "./domain/seed.js";

const root = fileURLToPath(new URL("..", import.meta.url));
const config = loadConfig();
const db = openDatabase(config.database ?? join(root, "data", "store.db"));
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
  const port = Number(values.port ?? config.port);
  const app = createApp(db);
  app.locals.log = console.log;
  const server = app.listen(port, "127.0.0.1", () =>
    console.log(`Storefront on http://localhost:${port}`),
  );

  function shutdown(signal) {
    console.log(`${signal} received, closing`);
    server.close(() => process.exit(0));
    setTimeout(() => process.exit(1), config.shutdownTimeoutMs).unref();
  }

  process.on("SIGTERM", shutdown);
  process.on("SIGINT", shutdown);
}
