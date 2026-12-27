// Custom filters receive the filtered text and the filter's options.
function money(text, options) {
  return `${Number(text).toFixed(2)} ${options.currency ?? 'EUR'}`;
}

export const filters = {
  money,
  shout: (text) => text.toUpperCase(),
};
