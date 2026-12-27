import { getContext, setContext } from 'svelte';

const KEY = Symbol('cart');

export class Cart {
  /** @type {{ id: string; priceCents: number }[]} */
  items = $state([]);
  total = $derived(this.items.reduce((sum, item) => sum + item.priceCents, 0));

  /** @param {{ id: string; priceCents: number }} product */
  add(product) {
    this.items.push({ id: product.id, priceCents: product.priceCents });
  }
}

export function setCart() {
  return setContext(KEY, new Cart());
}

/** @returns {Cart} */
export function getCart() {
  return getContext(KEY);
}
