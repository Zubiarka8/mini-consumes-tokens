/** @typedef {import('../reviews.js').Review} Review */
/** @typedef {{ id: string; name: string; priceCents: number; reviews: Review[] }} Product */

/** @type {Map<string, Product>} */
const products = new Map([['p1', { id: 'p1', name: 'Desk lamp', priceCents: 3900, reviews: [] }]]);

export async function listProducts() {
  return [...products.values()];
}

/** @param {string} id */
export async function findProduct(id) {
  return products.get(id);
}

/** @param {string} id @param {Review} review */
export async function addReview(id, review) {
  products.get(id)?.reviews.push(review);
}
