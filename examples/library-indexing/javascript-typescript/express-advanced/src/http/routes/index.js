import { Router } from 'express';
import { productsRouter } from './products.js';

export function apiRouter(services) {
  const router = Router();
  router.get('/health', (req, res) => {
    res.json({ status: 'ok' });
  });
  router.use('/products', productsRouter(services));
  return router;
}
