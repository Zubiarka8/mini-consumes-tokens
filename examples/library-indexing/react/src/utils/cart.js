export function addToCart(cart, product) {
  const existing = cart.find(item => item.id === product.id);
  if (existing) {
    return cart.map(item => item.id === product.id ? { ...item, quantity: item.quantity + 1 } : item);
  }
  return [...cart, { ...product, quantity: 1 }];
}

export function cartTotal(cart) {
  return cart.reduce((total, item) => total + item.price * item.quantity, 0);
}
