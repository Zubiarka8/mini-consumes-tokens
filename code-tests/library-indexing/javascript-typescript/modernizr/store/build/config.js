// A custom build, in the shape of the documented `modernizr-config.json`.
export const config = {
  minify: true,
  options: ['setClasses', 'addTest', 'mq', 'prefixed', 'atRule', 'hasEvent'],
  'feature-detects': ['img/webp', 'css/flexgap', 'storage/localstorage', 'touchevents'],
};

export function outputPath(dir) {
  return `${dir}/modernizr-custom.js`;
}
