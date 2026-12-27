const products = [
  { id: 'p1', name: 'Notebook', price: 4.5 },
  { id: 'p2', name: 'Pencil', price: 1.25 },
];

export function listProducts(query = '') {
  const needle = query.trim().toLowerCase();
  return products.filter((product) => product.name.toLowerCase().includes(needle));
}

export function findProduct(id) {
  return products.find((product) => product.id === id) ?? null;
}
