export function addToCart(cart, product) {
  const current = cart.find(item => item.id === product.id);
  return current
    ? cart.map(item => item.id === product.id ? { ...item, quantity: item.quantity + 1 } : item)
    : [...cart, { ...product, quantity: 1 }];
}
export function cartTotal(cart) {
  return cart.reduce((total, item) => total + item.price * item.quantity, 0);
}
