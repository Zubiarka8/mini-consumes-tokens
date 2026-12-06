import { Router } from 'express';
import { validateBody } from '../middleware/validate.js';
import { reviewsRouter } from './reviews.js';

export function productsRouter({ products, reviews }) {
  const router = Router();

  // Load the product once for every route that names :productId.
  router.param('productId', (req, res, next, id) => {
    req.product = products.get(id);
    next();
  });

  router
    .route('/')
    .get((req, res) => {
      res.json(products.list({ minPrice: Number(req.query.minPrice ?? 0) }));
    })
    .post(validateBody({ name: 'string', priceCents: 'number' }), (req, res) => {
      res.status(201).json(products.create(req.body));
    });

  router.get('/:productId', (req, res) => {
    res.json(req.product);
  });

  router.use('/:productId/reviews', reviewsRouter({ reviews }));

  return router;
}
