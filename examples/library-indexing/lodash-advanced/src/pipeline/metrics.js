import _ from 'lodash';
import sumBy from 'lodash/sumBy.js';
import { cleanOrders, lineTotal } from './orders.js';

export function revenueByRegion(orders) {
  return _.chain(orders)
    .groupBy('region')
    .mapValues((group) => sumBy(group, lineTotal))
    .value();
}

export function topCustomers(orders, count) {
  return _(orders)
    .groupBy('customer')
    .map((group, customer) => ({ customer, total: sumBy(group, lineTotal) }))
    .orderBy(['total'], ['desc'])
    .take(count)
    .value();
}

export const reportPipeline = _.flow([cleanOrders, revenueByRegion]);
