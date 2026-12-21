export default defineNuxtConfig({
  compatibilityDate: "2026-12-01",
  devtools: { enabled: false },
  // Bootstrap is bundled from node_modules into the app CSS; no CDN.
  css: ["bootstrap/dist/css/bootstrap.min.css", "~/assets/store.css"],
  app: {
    head: {
      htmlAttrs: { lang: "en" },
      meta: [
        { name: "viewport", content: "width=device-width, initial-scale=1" },
      ],
      title: "Mudskipper Supply",
    },
  },
});
