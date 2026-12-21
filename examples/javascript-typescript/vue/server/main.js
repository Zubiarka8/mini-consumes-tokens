import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { openDatabase } from "./db.js";
import { createApi } from "./http.js";
import { seed } from "./seed.js";

const root = fileURLToPath(new URL("..", import.meta.url));
const db = openDatabase(process.env.STORE_DB ?? join(root, "data", "store.db"));
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".jpg": "image/jpeg",
  ".md": "text/markdown",
};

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
  await serve(Number(values.port ?? process.env.PORT ?? 5173));
}

async function serve(port) {
  const api = createApi(db);
  const frontend =
    process.env.NODE_ENV === "production" ? serveDist : await viteMiddleware();
  const server = createServer((req, res) =>
    api(req, res, () => frontend(req, res)),
  );
  server.listen(port, "127.0.0.1", () =>
    console.log(`Storefront on http://localhost:${port}`),
  );
}

async function viteMiddleware() {
  const { createServer: createVite } = await import("vite");
  const vite = await createVite({
    root,
    server: { middlewareMode: true },
    appType: "spa",
  });
  return vite.middlewares;
}

// Production: built assets, with index.html as the SPA fallback for client-side routes.
async function serveDist(req, res) {
  const dist = join(root, "dist");
  const path = normalize(
    join(
      dist,
      decodeURIComponent(new URL(req.url, "http://localhost").pathname),
    ),
  );
  const file =
    path.startsWith(dist) && extname(path) ? path : join(dist, "index.html");
  try {
    const body = await readFile(file);
    res.writeHead(200, {
      "Content-Type": TYPES[extname(file)] ?? "application/octet-stream",
    });
    res.end(body);
  } catch {
    res.writeHead(404, { "Content-Type": "text/plain" }).end("Not found");
  }
}
