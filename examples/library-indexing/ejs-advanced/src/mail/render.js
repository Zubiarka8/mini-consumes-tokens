import { readFileSync } from 'node:fs';
import ejs from 'ejs';
import { orderTotal } from '../services/orders.js';

// Custom delimiters keep `[? ?]` apart from the `<% %>` of HTML views.
const csvOptions = { delimiter: '?', openDelimiter: '[', closeDelimiter: ']', escape: escapeCsv };

function escapeCsv(value) {
  const text = String(value);
  return /[",\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

function loadTemplate(path) {
  return readFileSync(path, 'utf8').trimEnd();
}

ejs.fileLoader = loadTemplate;

export function receiptHtml(viewsDir, order) {
  // Without a callback and with `async: true`, renderFile returns a promise.
  return ejs.renderFile(`${viewsDir}/mail/receipt.ejs`, { order, total: orderTotal(order) }, {
    async: true,
    views: [viewsDir],
    strict: true,
    _with: false,
    localsName: 'mail',
  });
}

export const ordersCsv = ejs.compile('[? orders.forEach((o) => { ?][?= o.id ?],[?= o.customer ?]\n[? }) ?]', csvOptions);
