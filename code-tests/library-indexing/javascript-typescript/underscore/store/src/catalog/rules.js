export function inStock(book) {
  return book.stock > 0;
}

export function priceBand(book) {
  if (book.price < 10) return 'budget';
  return book.price < 30 ? 'standard' : 'premium';
}
