const products = [
  { id: 'p1', name: 'Desk lamp', priceCents: 3900, stock: 4 },
  { id: 'p2', name: 'Notebook', priceCents: 650, stock: 0 },
];

export function listProducts() {
  return products.map((product) => ({ ...product }));
}

export function findProduct(id) {
  return products.find((product) => product.id === id);
}

export function formatPrice(cents) {
  return `€${(cents / 100).toFixed(2)}`;
}
