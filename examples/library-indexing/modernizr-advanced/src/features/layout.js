// Pure decisions over detection results, so they can be tested without a browser.
export function layoutFor(features) {
  if (!features.flexgap) return 'stacked';
  return features.wide ? 'grid' : 'columns';
}

export function imageFormat(webp) {
  return webp ? 'webp' : 'jpeg';
}

export function prefixed(name) {
  return `--app-${name}`;
}
