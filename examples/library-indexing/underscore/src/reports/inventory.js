import _ from 'underscore';

export function inventoryReport(products) {
  return _.mapObject(_.groupBy(products, 'category'), items => ({
    count: items.length,
    total: _.reduce(items, (sum, item) => sum + item.price, 0),
    names: _.pluck(_.sortBy(items, 'name'), 'name'),
  }));
}
