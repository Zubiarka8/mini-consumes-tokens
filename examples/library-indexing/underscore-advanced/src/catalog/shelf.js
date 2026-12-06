import _ from 'underscore';
import { groupBy, indexBy, partial } from 'underscore';
import { inStock, priceBand } from './rules.js';

function discounted(rate, book) {
  return { ...book, price: Math.round(book.price * (1 - rate) * 100) / 100 };
}

export const clearance = partial(discounted, 0.3);

export function shelves(books) {
  return _.chain(books)
    .filter(inStock)
    .sortBy('title')
    .groupBy(priceBand)
    .value();
}

export function byIsbn(books) {
  return indexBy(books, 'isbn');
}

export function byAuthor(books) {
  return groupBy(books, (book) => book.author);
}
