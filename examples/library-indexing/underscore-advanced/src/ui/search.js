import _ from 'underscore';

export function matches(query, book) {
  return book.title.toLowerCase().includes(query.toLowerCase());
}

export function bindSearch(input, books, onResults) {
  const search = _.debounce(() => {
    onResults(_.filter(books, _.partial(matches, input.value)));
  }, 150);
  input.addEventListener('input', search);
  return search;
}

_.mixin({ capitalize: (text) => text.charAt(0).toUpperCase() + text.slice(1) });
