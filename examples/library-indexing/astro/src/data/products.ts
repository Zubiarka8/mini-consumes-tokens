export interface Product { id: string; name: string; price: number; description: string; }
export const products: Product[] = [
  { id: 'notebook', name: 'Notebook', price: 5, description: 'A lined notebook.' },
  { id: 'pencil', name: 'Pencil', price: 2, description: 'A graphite pencil.' },
];
