const products = [
  { id: 'p1', name: 'Notebook', price: 4.5 },
  { id: 'p2', name: 'Fountain pen', price: 24 },
];

export function listProducts(query = '') {
  const needle = query.toLowerCase();
  return products.filter((product) => product.name.toLowerCase().includes(needle));
}

export function findProduct(id) {
  return products.find((product) => product.id === id) ?? null;
}

export function formatPrice(value) {
  return `${Number(value).toFixed(2)} EUR`;
}
