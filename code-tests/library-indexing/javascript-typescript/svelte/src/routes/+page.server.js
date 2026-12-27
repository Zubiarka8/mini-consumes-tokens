import { listProducts } from '#lib/server/products.js';

export function load({ url }) {
  const query = url.searchParams.get('q') ?? '';
  return { query, products: listProducts(query) };
}
