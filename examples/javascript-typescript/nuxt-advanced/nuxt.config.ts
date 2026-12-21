export default defineNuxtConfig({
  compatibilityDate: '2026-12-01',
  runtimeConfig: {
    adminToken: '',
  },
  routeRules: {
    '/': { swr: 60 },
    '/admin': { ssr: false },
  },
});
