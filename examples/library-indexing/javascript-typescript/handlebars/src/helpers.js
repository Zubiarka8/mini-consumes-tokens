// Plain functions, registered as Handlebars helpers in render.js.
export function formatPrice(value) {
  return `${Number(value).toFixed(2)} EUR`;
}

export function pluralize(count, singular, plural) {
  return count === 1 ? singular : plural;
}

// Block helper: renders the block when the product is in stock, else the
// {{else}} branch, as in the Handlebars block-helpers guide.
export function inStock(product, options) {
  return product.stock > 0 ? options.fn(product) : options.inverse(product);
}
