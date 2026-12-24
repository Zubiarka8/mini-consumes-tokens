import type { Product } from '../api/products.ts';

export interface CartLine {
  product: Product;
  quantity: number;
}

export type CartAction =
  | { type: 'added'; product: Product }
  | { type: 'removed'; productId: string }
  | { type: 'cleared' };

export function cartReducer(lines: CartLine[], action: CartAction): CartLine[] {
  switch (action.type) {
    case 'added': {
      const existing = lines.find((line) => line.product.id === action.product.id);
      if (existing) {
        return lines.map((line) => (line === existing ? { ...line, quantity: line.quantity + 1 } : line));
      }
      return [...lines, { product: action.product, quantity: 1 }];
    }
    case 'removed':
      return lines.filter((line) => line.product.id !== action.productId);
    case 'cleared':
      return [];
  }
}

export function cartTotal(lines: CartLine[]): number {
  return lines.reduce((sum, line) => sum + line.product.priceCents * line.quantity, 0);
}
