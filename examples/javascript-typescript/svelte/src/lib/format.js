/** Formats integer cents as a euro amount. */
export function formatPrice(cents, currency = "€") {
  const sign = cents < 0 ? "-" : "";
  return `${sign}${currency}${(Math.abs(cents) / 100).toFixed(2)}`;
}

export function formatDate(iso) {
  return iso ? iso.slice(0, 10) : "";
}

export const STATUS_LABELS = {
  pending: "Pending",
  packed: "Packed",
  in_transit: "In transit",
  delivered: "Delivered",
  cancelled: "Cancelled",
};
