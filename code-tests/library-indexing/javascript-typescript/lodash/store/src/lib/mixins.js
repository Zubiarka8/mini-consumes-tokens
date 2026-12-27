import _ from 'lodash';

export function percentOf(value, total) {
  return total === 0 ? 0 : _.round((value / total) * 100, 1);
}

// Adds `percentOf` to lodash, so callers write `_.percentOf(...)`.
export function installMixins() {
  _.mixin({ percentOf });
}
