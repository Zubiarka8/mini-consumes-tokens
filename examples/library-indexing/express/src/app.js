import express from 'express';
import { productsRouter } from './routes/products.js';
import { requestLogger } from './middleware/requestLogger.js';
import { errorHandler, notFound } from './middleware/errorHandler.js';

export function health(req, res) {
  res.json({ status: 'ok' });
}

export function createApp() {
  const app = express();
  app.use(express.json());
  app.use(requestLogger);
  app.get('/health', health);
  app.use('/products', productsRouter);
  app.use(notFound);
  app.use(errorHandler);
  return app;
}
