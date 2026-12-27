export function loadConfig(env = process.env) {
  return {
    port: Number(env.PORT ?? 3000),
    database: env.STORE_DB,
    shutdownTimeoutMs: Number(env.SHUTDOWN_TIMEOUT_MS ?? 10_000),
  };
}
