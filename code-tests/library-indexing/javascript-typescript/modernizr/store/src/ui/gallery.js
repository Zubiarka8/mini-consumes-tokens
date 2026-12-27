import { registerCustomTests } from '../features/detect.js';
import { prefixed } from '../features/layout.js';
import { canAnimate, currentLayout, transformProperty, whenImagesReady } from '../features/runtime.js';

export function mountGallery(Modernizr, root) {
  registerCustomTests(Modernizr, root.ownerDocument);
  root.dataset.layout = currentLayout(Modernizr);
  root.style.setProperty(prefixed('transform'), transformProperty(Modernizr));
  root.classList.toggle('animated', canAnimate(Modernizr));
  whenImagesReady(Modernizr, (format) => {
    root.dataset.images = format;
  });
}
