import pug from 'pug';
import { filters } from './filters.js';

export function compileReport(viewsDir) {
  return pug.compileFile(`${viewsDir}/pages/report.pug`, {
    basedir: viewsDir,
    filters,
    globals: ['Intl'],
    cache: true,
  });
}

// A standalone browser function, named so the bundle can call it.
export function badgeClientSource(viewsDir) {
  return pug.compileFileClient(`${viewsDir}/mixins/badge-client.pug`, {
    basedir: viewsDir,
    name: 'renderBadge',
  });
}
