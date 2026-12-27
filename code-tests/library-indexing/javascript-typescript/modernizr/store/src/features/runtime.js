import { imageFormat, layoutFor } from './layout.js';

export function currentLayout(Modernizr) {
  return layoutFor({ flexgap: Modernizr.flexgap, wide: Modernizr.mq('(min-width: 900px)') });
}

export function transformProperty(Modernizr) {
  return Modernizr.prefixed('transform') || 'transform';
}

export function whenImagesReady(Modernizr, onReady) {
  // `webp` is an async detect: `Modernizr.on` calls back once it has run.
  Modernizr.on('webp', (supported) => onReady(imageFormat(supported)));
}

export function canAnimate(Modernizr) {
  return Boolean(Modernizr.atRule('keyframes')) && Modernizr.hasEvent('animationend');
}
