import { products } from '../data/products.js';

export function listProducts() {
  return products.map(product => ({ ...product }));
}

export function filterProducts(items, query) {
  const term = query.trim().toLowerCase();
  return items.filter(product => product.name.toLowerCase().includes(term));
}
