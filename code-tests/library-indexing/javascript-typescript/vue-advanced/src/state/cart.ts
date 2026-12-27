import { computed, inject, readonly, ref, type InjectionKey } from 'vue';
import type { CartLine, Product } from '../types.ts';
import { addLine, cartTotal } from './cart-core.ts';

export function createCart() {
  const lines = ref<CartLine[]>([]);
  return {
    lines: readonly(lines),
    count: computed(() => lines.value.reduce((n, line) => n + line.quantity, 0)),
    total: computed(() => cartTotal(lines.value)),
    add(product: Product, quantity = 1) {
      lines.value = addLine(lines.value, product, quantity);
    },
  };
}

export type Cart = ReturnType<typeof createCart>;

export const cartKey: InjectionKey<Cart> = Symbol('cart');

export function useCart(): Cart {
  const cart = inject(cartKey);
  if (!cart) throw new Error('useCart() needs app.provide(cartKey, createCart())');
  return cart;
}
