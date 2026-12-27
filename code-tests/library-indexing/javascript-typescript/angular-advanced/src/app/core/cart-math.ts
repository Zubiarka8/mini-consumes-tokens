import type { Product } from './product.ts';

export interface CartLine {
  product: Product;
  quantity: number;
}

export function withProduct(lines: readonly CartLine[], product: Product): CartLine[] {
  const found = lines.some((line) => line.product.id === product.id);
  if (!found) return [...lines, { product, quantity: 1 }];
  return lines.map((line) => (line.product.id === product.id ? { ...line, quantity: line.quantity + 1 } : line));
}

export function totalCents(lines: readonly CartLine[]): number {
  return lines.reduce((sum, line) => sum + line.product.priceCents * line.quantity, 0);
}
