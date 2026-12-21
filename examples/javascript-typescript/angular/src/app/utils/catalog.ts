import type { Product, CartItem } from '../models/product';

export function filterProducts(products: Product[], query: string): Product[] {
  const term = query.trim().toLowerCase();
  return products.filter(product => product.name.toLowerCase().includes(term));
}
export function addToCart(cart: CartItem[], product: Product): CartItem[] {
  return cart.some(item => item.id === product.id)
    ? cart.map(item => item.id === product.id ? { ...item, quantity: item.quantity + 1 } : item)
    : [...cart, { ...product, quantity: 1 }];
}
export function cartTotal(cart: CartItem[]): number {
  return cart.reduce((total, item) => total + item.price * item.quantity, 0);
}
