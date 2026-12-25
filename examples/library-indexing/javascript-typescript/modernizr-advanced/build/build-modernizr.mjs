import { writeFileSync } from 'node:fs';
import modernizr from 'modernizr';
import { config, outputPath } from './config.js';

export function buildModernizr(dir) {
  modernizr.build(config, (result) => {
    writeFileSync(outputPath(dir), result);
  });
}

buildModernizr('public');
