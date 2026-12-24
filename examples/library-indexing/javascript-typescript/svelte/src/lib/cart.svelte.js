export const cart = $state({ items: [] });

export function addToCart(product) {
  cart.items.push(product);
}

export function cartTotal() {
  return cart.items.reduce((sum, item) => sum + item.price, 0);
}
