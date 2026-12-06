import { Router } from 'express';
import { listProducts, findProduct } from '../services/catalog.js';

const router = Router();

router.get('/', (req, res) => {
  res.render('products/index', { title: 'Products', products: listProducts() });
});

router.get('/:id', (req, res) => {
  const product = findProduct(req.params.id);
  if (!product) {
    res.status(404).render('products/missing', { title: 'Not found', id: req.params.id });
    return;
  }
  res.render('products/show', { title: product.name, product });
});

export default router;
