import pug from 'pug';
import { fileURLToPath } from 'node:url';
import { formatPrice } from '../services/catalog.js';

const templatePath = fileURLToPath(new URL('../../views/mail/receipt.pug', import.meta.url));

// Compile once and reuse the template function, as the Pug API guide recommends.
const renderReceipt = pug.compileFile(templatePath, { cache: true });

export function buildReceipt(order) {
  const total = order.lines.reduce((sum, line) => sum + line.priceCents * line.quantity, 0);
  return renderReceipt({ order, total, formatPrice });
}
