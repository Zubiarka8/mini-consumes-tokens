import { buildSite } from './build/site.js';

const root = new URL('..', import.meta.url).pathname;

buildSite(`${root}views`, `${root}dist`);
