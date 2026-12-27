import _ from 'underscore';

// Mustache-style interpolation, as in the `_.templateSettings` documentation.
const settings = { interpolate: /\{\{(.+?)\}\}/g, escape: /\{\{-(.+?)\}\}/g };

export const bookRow = _.template('<li>{{- title }} ({{ band }})</li>', settings);

export function renderShelf(band, books) {
  return books.map((book) => bookRow({ title: book.title, band })).join('');
}
