import { error } from '@sveltejs/kit';
import { findProduct } from '../../../lib/server/products.js';

export function load({ params }) {
  const product = findProduct(params.id);
  if (!product) error(404, 'Product not found');
  return { product };
}
