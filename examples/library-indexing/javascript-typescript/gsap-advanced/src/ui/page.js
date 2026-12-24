import { gsap } from 'gsap';
import { registerEffects } from '../animations/effects.js';
import { heroTimeline } from '../animations/hero.js';
import { revealSections } from '../animations/scroll.js';

// `gsap.context` scopes selectors and reverts every animation on cleanup.
export function mountPage(root) {
  registerEffects();
  const ctx = gsap.context(() => {
    const mm = gsap.matchMedia();
    mm.add('(prefers-reduced-motion: no-preference)', () => {
      heroTimeline(root);
      revealSections(gsap.utils.toArray('section', root));
    });
  }, root);
  return () => ctx.revert();
}
