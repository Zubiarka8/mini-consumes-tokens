/** @type {import('next').NextConfig} */
export default {
  // Enables forbidden() and app/forbidden.tsx for 403 responses.
  experimental: { authInterrupts: true },
  outputFileTracingRoot: import.meta.dirname,
};
