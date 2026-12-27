import { listProducts } from '#lib/server/db.js';

/** @type {import('./$types').PageServerLoad} */
export async function load() {
  return { products: await listProducts() };
}
