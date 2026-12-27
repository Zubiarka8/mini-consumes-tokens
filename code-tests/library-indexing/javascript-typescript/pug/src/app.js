import express from 'express';
import { fileURLToPath } from 'node:url';
import orders from './routes/orders.js';
import products from './routes/products.js';
import { formatPrice } from './services/catalog.js';

export function createApp() {
  const app = express();
  app.set('views', fileURLToPath(new URL('../views', import.meta.url)));
  app.set('view engine', 'pug');
  app.locals.formatPrice = formatPrice;
  app.use(express.json());
  app.use('/products', products);
  app.use('/orders', orders);
  return app;
}
