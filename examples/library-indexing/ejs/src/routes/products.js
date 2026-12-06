import { Router } from 'express';
import { findProduct, listProducts } from '../services/catalog.js';

export const products = Router();

products.get('/', (req, res) => {
  const query = String(req.query.q ?? '');
  res.render('products/index', { title: 'Products', query, products: listProducts(query) });
});

products.get('/:id', (req, res) => {
  const product = findProduct(req.params.id);
  if (!product) {
    res.status(404).render('products/missing', { title: 'Not found', id: req.params.id });
    return;
  }
  res.render('products/show', { title: product.name, product });
});
