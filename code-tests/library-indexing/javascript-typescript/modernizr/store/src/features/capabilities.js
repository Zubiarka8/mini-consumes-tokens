export function registerCatalogueTests(modernizr, document) {
  modernizr.addTest('productdialog', () => typeof document.createElement('dialog').showModal === 'function');
  modernizr.addTest('producttemplate', () => 'content' in document.createElement('template'));
}
export function selectCatalogueMode(modernizr) {
  return modernizr.productdialog && modernizr.producttemplate ? 'interactive' : 'basic';
}
