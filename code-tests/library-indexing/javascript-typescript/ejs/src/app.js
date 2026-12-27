import express from 'express';
import { fileURLToPath } from 'node:url';
import { products } from './routes/products.js';
import { formatPrice } from './services/catalog.js';

export function createApp() {
  const app = express();
  app.set('view engine', 'ejs');
  app.set('views', fileURLToPath(new URL('../views', import.meta.url)));
  // Available in every view as `formatPrice(…)`.
  app.locals.formatPrice = formatPrice;
  app.use('/products', products);
  return app;
}
