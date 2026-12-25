import { Router } from 'express';
import { createProduct, indexProducts, showProduct } from '../controllers/products.js';
import { requireApiKey } from '../middleware/requireApiKey.js';

export const productsRouter = Router();

productsRouter.get('/', indexProducts);
productsRouter.route('/:id').get(showProduct);
productsRouter.post('/', requireApiKey, createProduct);
