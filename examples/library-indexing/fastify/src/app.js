import Fastify from 'fastify';
import catalogPlugin from './plugins/catalog.js';
import productRoutes from './routes/products.js';
import { reportDuration, startTimer } from './hooks/requestTimer.js';

export function buildApp(options = {}) {
  const app = Fastify(options);
  app.addHook('onRequest', startTimer);
  app.addHook('onSend', reportDuration);
  app.register(catalogPlugin);
  app.register(productRoutes, { prefix: '/products' });
  app.get('/health', async () => ({ status: 'ok' }));
  return app;
}
