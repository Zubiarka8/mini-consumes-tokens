import express from 'express';
import { apiRouter } from './http/routes/index.js';
import { errorHandler, notFound } from './http/middleware/errors.js';
import { InMemoryProductRepository } from './domain/products/repository.js';
import { createProductService } from './domain/products/service.js';
import { createReviewService } from './domain/reviews/service.js';

export function createServices({ repository = new InMemoryProductRepository() } = {}) {
  return {
    products: createProductService(repository),
    reviews: createReviewService(),
  };
}

export function createApp(services = createServices()) {
  const app = express();
  app.disable('x-powered-by');
  app.use(express.json({ limit: '100kb' }));
  app.use('/api', apiRouter(services));
  app.use(notFound);
  app.use(errorHandler);
  return app;
}
