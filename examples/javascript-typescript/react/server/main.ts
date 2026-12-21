import { existsSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { openDatabase } from "./db.ts";
import { createApp } from "./http.ts";

const path = process.env.STORE_DB ?? "data/store.sqlite3";
const port = Number(process.env.PORT ?? 8787);
const dist = resolve(import.meta.dirname, "../dist");

mkdirSync(dirname(path), { recursive: true });
createApp(openDatabase(path), existsSync(dist) ? dist : null).listen(
  port,
  "127.0.0.1",
  () =>
    console.log(
      `Storefront API on http://127.0.0.1:${port} (database ${path})`,
    ),
);
