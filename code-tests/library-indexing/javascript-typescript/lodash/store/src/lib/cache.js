import debounce from 'lodash/debounce.js';
import memoize from 'lodash/memoize.js';
import { reportPipeline } from '../pipeline/metrics.js';

export const cachedRevenue = memoize(reportPipeline, (orders) => orders.length);

export function createSaver(save, wait = 200) {
  return debounce(save, wait, { maxWait: 1000 });
}
