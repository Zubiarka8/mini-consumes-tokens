import _ from 'lodash';

export function lineTotal(order) {
  return order.quantity * order.unitPrice;
}

export function normalize(raw) {
  return _.defaults({}, raw, { region: 'unknown', quantity: 1 });
}

export const isValid = _.conforms({
  quantity: (n) => n > 0,
  unitPrice: (n) => n >= 0,
});

export function cleanOrders(rawOrders) {
  return _.filter(_.map(rawOrders, normalize), isValid);
}
