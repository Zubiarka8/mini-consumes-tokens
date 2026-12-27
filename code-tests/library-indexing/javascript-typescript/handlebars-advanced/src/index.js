import { createEngine, precompileInvoice } from './engine.js';

const invoice = {
  number: 'A-17',
  currency: 'EUR',
  paid: false,
  due: '2026-11-30',
  today: '2026-12-06',
  payUrl: 'https://example.com/pay?id=A-17&x="1"',
  lines: [
    { description: 'Hosting', quantity: 1, amount: 1200 },
    { description: 'Domain', quantity: 2, amount: 900 },
  ],
};

export function main(dir) {
  const engine = createEngine(dir);
  console.log(engine.invoice(invoice));
  console.log(precompileInvoice(dir).length);
}
