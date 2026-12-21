export function loadConfig(env = process.env) {
  return {
    port: Number(env.PORT ?? 3000),
    shutdownTimeoutMs: Number(env.SHUTDOWN_TIMEOUT_MS ?? 10_000),
  };
}
