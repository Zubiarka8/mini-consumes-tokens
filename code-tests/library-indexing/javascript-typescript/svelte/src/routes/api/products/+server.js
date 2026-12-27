import { json } from '@sveltejs/kit';
import { listProducts } from '../../../lib/server/products.js';

export function GET({ url }) {
  return json(listProducts(url.searchParams.get('q') ?? ''));
}
