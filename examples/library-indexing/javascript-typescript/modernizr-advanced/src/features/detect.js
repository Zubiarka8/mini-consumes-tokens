function supportsDialog(doc) {
  return typeof doc.createElement('dialog').showModal === 'function';
}

function supportsPopover(doc) {
  return 'popover' in doc.createElement('div');
}

export function registerCustomTests(Modernizr, doc) {
  Modernizr.addTest('dialog', supportsDialog(doc));
  Modernizr.addTest({
    popover: () => supportsPopover(doc),
    container: () => CSS.supports('container-type: inline-size'),
  });
}
