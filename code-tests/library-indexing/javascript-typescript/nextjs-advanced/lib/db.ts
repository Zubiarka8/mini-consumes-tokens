import 'server-only';
import type { ProductInput } from './validation.ts';

export interface Product extends ProductInput {
  createdAt: Date;
}

const products = new Map<string, Product>([
  ['desk-lamp', { name: 'Desk lamp', slug: 'desk-lamp', priceCents: 3900, createdAt: new Date(0) }],
]);

export async function listProducts(): Promise<Product[]> {
  return [...products.values()].sort((a, b) => a.name.localeCompare(b.name));
}

export async function findProduct(slug: string): Promise<Product | undefined> {
  return products.get(slug);
}

export async function insertProduct(input: ProductInput): Promise<Product> {
  const product = { ...input, createdAt: new Date() };
  products.set(product.slug, product);
  return product;
}
