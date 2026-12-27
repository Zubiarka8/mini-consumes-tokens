import _ from 'lodash';

export function inventoryReport(products) {
  const groups = _.groupBy(products, 'category');
  return _.mapValues(groups, items => ({
    count: items.length,
    total: _.sumBy(items, 'price'),
    names: _.map(_.orderBy(items, ['name'], ['asc']), 'name'),
  }));
}
