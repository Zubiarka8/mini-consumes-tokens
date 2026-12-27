export function formatMoney(cents, currency) {
  return `${(cents / 100).toFixed(2)} ${currency}`;
}

export function sumLines(lines) {
  return lines.reduce((sum, line) => sum + line.amount * line.quantity, 0);
}
