export function formatPrice(price: number): string {
  return `${price.toFixed(2)} EUR`;
}

export function usePrice() {
  return { formatPrice };
}
