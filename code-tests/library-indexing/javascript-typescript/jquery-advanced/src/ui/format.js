export function clamp(value, min, max) {
  return Math.min(Math.max(value, min), max);
}

export function formatTotal(cents) {
  return `$${(cents / 100).toFixed(2)}`;
}

export function cartTotal(items) {
  return items.reduce((sum, item) => sum + item.price * item.quantity, 0);
}
