import _ from 'lodash';
import template from 'lodash/template.js';

const row = template('<%= region %>: <%- total %>');

export function formatMoney(value) {
  return `$${_.round(value, 2).toFixed(2)}`;
}

export function formatReport(totals) {
  return _.map(_.toPairs(totals), ([region, total]) => row({ region, total: formatMoney(total) }));
}
