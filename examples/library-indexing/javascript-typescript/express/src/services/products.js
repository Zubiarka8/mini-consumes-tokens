import { products } from '../data/products.js';

export function listProducts(query = '') {
  const needle = query.trim().toLowerCase();
  return products.filter((product) => product.name.toLowerCase().includes(needle));
}

export function findProduct(id) {
  return products.find((product) => product.id === id) ?? null;
}

export function validateProduct(input) {
  const errors = [];
  if (!input || typeof input.name !== 'string' || input.name.trim() === '') errors.push('name is required');
  if (!input || !Number.isFinite(input.price) || input.price < 0) errors.push('price must be a non-negative number');
  return errors;
}
