import { mkdirSync, writeFileSync } from 'node:fs';
import { loadReport, summarize } from '../data/report.js';
import { badgeClientSource, compileReport } from './compile.js';

export function buildSite(viewsDir, outDir) {
  const report = loadReport();
  const renderReport = compileReport(viewsDir);
  mkdirSync(outDir, { recursive: true });
  writeFileSync(`${outDir}/index.html`, renderReport({ report, summary: summarize(report) }));
  writeFileSync(`${outDir}/badge.js`, badgeClientSource(viewsDir));
}
