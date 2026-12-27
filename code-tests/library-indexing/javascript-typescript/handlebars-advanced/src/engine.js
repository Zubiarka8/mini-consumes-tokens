import { readFileSync } from 'node:fs';
import Handlebars from 'handlebars';
import { ifOverdue, makeLink } from './helpers/blocks.js';
import { formatMoney, sumLines } from './helpers/money.js';

function read(dir, name) {
  return readFileSync(`${dir}/${name}.hbs`, 'utf8');
}

// An isolated environment, so helpers and partials never leak into the global one.
export function createEngine(dir) {
  const hb = Handlebars.create();
  hb.registerHelper({
    money: formatMoney,
    total: (lines, currency) => formatMoney(sumLines(lines), currency),
  });
  hb.registerHelper('ifOverdue', ifOverdue);
  hb.registerHelper('link', makeLink(hb));
  hb.registerPartial('line', read(dir, 'partials/line'));
  return { invoice: hb.compile(read(dir, 'invoice'), { strict: true }) };
}

export function precompileInvoice(dir) {
  return Handlebars.precompile(read(dir, 'invoice'));
}
