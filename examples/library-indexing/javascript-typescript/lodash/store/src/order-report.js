import _ from 'lodash';
import { createSaver, cachedRevenue } from './lib/cache.js';
import { installMixins } from './lib/mixins.js';
import { topCustomers } from './pipeline/metrics.js';
import { cleanOrders } from './pipeline/orders.js';
import { formatReport } from './pipeline/format.js';

const RAW = [
  { customer: 'ada', region: 'north', quantity: 2, unitPrice: 10 },
  { customer: 'bob', region: 'south', quantity: 1, unitPrice: 25 },
  { customer: 'ada', region: 'south', quantity: 3, unitPrice: 5 },
  { customer: 'cy', quantity: 0, unitPrice: 99 },
];

export function showOrderReport() {
  installMixins();
  const totals = cachedRevenue(RAW);
  const grand = _.sum(_.values(totals));
  const shares = _.mapValues(totals, (total) => _.percentOf(total, grand));
  const save = createSaver((text) => console.log(text));
  save(formatReport(totals).join('\n'));
  console.log(shares, topCustomers(cleanOrders(RAW), 2));
}
