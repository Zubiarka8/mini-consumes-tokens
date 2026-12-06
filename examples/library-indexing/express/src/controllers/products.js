import { findProduct, listProducts, validateProduct } from '../services/products.js';

export function indexProducts(req, res) {
  res.json(listProducts(req.query.q ?? ''));
}

export function showProduct(req, res, next) {
  const product = findProduct(req.params.id);
  if (!product) return next();
  res.json(product);
}

export function createProduct(req, res) {
  const errors = validateProduct(req.body);
  if (errors.length > 0) return res.status(422).json({ errors });
  res.status(201).json({ id: 'p-new', ...req.body });
}
