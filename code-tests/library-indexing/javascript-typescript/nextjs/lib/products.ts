export interface Product { id: string; name: string; price: number; description: string; }
const products: Product[] = [
  { id: 'notebook', name: 'Notebook', price: 5, description: 'A lined notebook.' },
  { id: 'pencil', name: 'Pencil', price: 2, description: 'A graphite pencil.' },
];
export function listProducts(): Product[] { return products.map(product => ({ ...product })); }
export function findProduct(id: string): Product | undefined {
  const product = products.find(item => item.id === id);
  return product ? { ...product } : undefined;
}
