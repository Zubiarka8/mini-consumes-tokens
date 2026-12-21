import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// The UI calls /api; in development Vite forwards it to the Node server started by `npm run api`.
export default defineConfig({
  plugins: [react()],
  server: { proxy: { "/api": `http://127.0.0.1:${process.env.PORT ?? 8787}` } },
});
