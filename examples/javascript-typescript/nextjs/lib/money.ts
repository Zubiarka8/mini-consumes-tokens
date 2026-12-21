export const locale = "en-IE";
export const currency = "EUR";

export function formatPrice(cents: number, locale: string = "en-IE"): string {
  return new Intl.NumberFormat(locale, { style: "currency", currency }).format(
    cents / 100,
  );
}

export function percentOf(cents: number, percent: number): number {
  return Math.round((cents * percent) / 100);
}
