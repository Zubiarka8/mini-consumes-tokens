export interface Product extends NewProduct {
  id: string;
}

const products = new Map<string, Product>([['p1', { id: 'p1', name: 'Desk lamp', priceCents: 3900 }]]);

export function listProducts(): Product[] {
  return [...products.values()];
}

export function findProduct(id: string): Product | undefined {
  return products.get(id);
}

export function insertProduct(input: NewProduct): Product {
  const product = { id: `p${products.size + 1}`, ...input };
  products.set(product.id, product);
  return product;
}
