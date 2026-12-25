import _ from 'lodash';
export function summarize(items) {
  return _.map(items, item => item.name);
}
export function map(value) { return value; }
