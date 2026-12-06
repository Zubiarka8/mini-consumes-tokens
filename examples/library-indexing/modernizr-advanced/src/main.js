import { mountGallery } from './ui/gallery.js';

// `Modernizr` is the global defined by public/modernizr-custom.js.
export function main() {
  mountGallery(Modernizr, document.querySelector('#gallery'));
  console.log(Modernizr.prefixed('boxSizing'), Modernizr.dialog);
}
