import { defineConfig } from "astro/config";
import node from "@astrojs/node";

// Every page reads the SQLite store per request, so the whole site renders on demand.
export default defineConfig({
  output: "server",
  adapter: node({ mode: "standalone" }),
});
