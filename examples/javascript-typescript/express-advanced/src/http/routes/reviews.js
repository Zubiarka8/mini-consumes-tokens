import { Router } from 'express';
import { validateBody } from '../middleware/validate.js';

export function reviewsRouter({ reviews }) {
  // mergeParams exposes :productId from the parent router.
  const router = Router({ mergeParams: true });

  router
    .route('/')
    .get((req, res) => {
      res.json(reviews.forProduct(req.product.id));
    })
    .post(validateBody({ rating: 'number', text: 'string' }), (req, res) => {
      res.status(201).json(reviews.add(req.product.id, req.body));
    });

  return router;
}
