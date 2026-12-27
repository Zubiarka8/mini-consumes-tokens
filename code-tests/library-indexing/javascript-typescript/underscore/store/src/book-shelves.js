import _ from 'underscore';
import { byAuthor, byIsbn, clearance, shelves } from './catalog/shelf.js';
import { renderShelf } from './ui/templates.js';
import { bindSearch } from './ui/search.js';

const books = [
  { isbn: '1', title: 'dune', author: 'Herbert', price: 9, stock: 2 },
  { isbn: '2', title: 'emma', author: 'Austen', price: 25, stock: 0 },
  { isbn: '3', title: 'ulysses', author: 'Joyce', price: 40, stock: 1 },
];

export function showBookShelves(root, input) {
  const html = _.map(shelves(books), (group, band) => renderShelf(_.capitalize(band), group));
  root.innerHTML = html.join('');
  console.log(byIsbn(books)['3'].title, clearance(books[2]).price, Object.keys(byAuthor(books)));
  bindSearch(input, books, (found) => console.log(_.pluck(found, 'title')));
}
