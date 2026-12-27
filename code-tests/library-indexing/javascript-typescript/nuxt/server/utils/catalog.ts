export interface Product {
  id: string;
  name: string;
  price: number;
}

const products: Product[] = [
  { id: 'p1', name: 'Notebook', price: 4.5 },
  { id: 'p2', name: 'Pencil', price: 1.25 },
];

export function listProducts(query = ''): Product[] {
  const needle = query.trim().toLowerCase();
  return products.filter((product) => product.name.toLowerCase().includes(needle));
}

export function findProduct(id: string): Product | null {
  return products.find((product) => product.id === id) ?? null;
}
