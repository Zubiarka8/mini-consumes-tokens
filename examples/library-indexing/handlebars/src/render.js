import { readFileSync } from 'node:fs';
import Handlebars from 'handlebars';
import { formatPrice, inStock, pluralize } from './helpers.js';

const templates = new URL('../templates/', import.meta.url);
const read = (name) => readFileSync(new URL(name, templates), 'utf8');

// An isolated environment keeps these helpers off the global instance.
export function createRenderer() {
  const hbs = Handlebars.create();
  hbs.registerHelper('price', formatPrice);
  hbs.registerHelper('pluralize', pluralize);
  hbs.registerHelper('inStock', inStock);
  hbs.registerPartial('productCard', read('partials/product-card.hbs'));
  const catalog = hbs.compile(read('catalog.hbs'), { strict: true });
  return { renderCatalog: (products) => catalog({ title: 'Catalog', products }) };
}
