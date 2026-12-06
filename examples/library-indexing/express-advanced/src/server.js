import { createApp } from './app.js';
import { loadConfig } from './config.js';

const config = loadConfig();
const server = createApp().listen(config.port, () => {
  console.log(`listening on http://localhost:${config.port}`);
});

function shutdown(signal) {
  console.log(`${signal} received, closing`);
  server.close(() => process.exit(0));
  setTimeout(() => process.exit(1), config.shutdownTimeoutMs).unref();
}

process.on('SIGTERM', shutdown);
process.on('SIGINT', shutdown);
