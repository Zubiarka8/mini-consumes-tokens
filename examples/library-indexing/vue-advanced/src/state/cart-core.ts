import type { CartLine, Product } from '../types.ts';

export function addLine(lines: CartLine[], product: Product, quantity: number): CartLine[] {
  const existing = lines.find((line) => line.product.id === product.id);
  if (!existing) return [...lines, { product, quantity }];
  return lines.map((line) => (line === existing ? { ...line, quantity: line.quantity + quantity } : line));
}

export function cartTotal(lines: CartLine[]): number {
  return lines.reduce((sum, line) => sum + line.product.priceCents * line.quantity, 0);
}
