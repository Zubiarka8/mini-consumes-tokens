export function formatPrice(cents: number, currency: string = "EUR"): string {
  return new Intl.NumberFormat("en-IE", { style: "currency", currency }).format(
    cents / 100,
  );
}

export function percentOf(cents: number, percent: number): number {
  return Math.round((cents * percent) / 100);
}
