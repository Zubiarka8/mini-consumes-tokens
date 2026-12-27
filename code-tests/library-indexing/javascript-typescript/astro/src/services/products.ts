import { products } from '../data/products.ts';

export function listProducts() { return products.map(product => ({ ...product })); }
export function findProduct(id: string) { return products.find(product => product.id === id); }
