// Shared by the API and the Angular app so prices always render the same way.
export const currency = "EUR";

export function formatMoney(cents, currency = "EUR") {
  return new Intl.NumberFormat("en-IE", { style: "currency", currency }).format(
    cents / 100,
  );
}

export function percentOf(cents, percent) {
  return Math.round((cents * percent) / 100);
}
