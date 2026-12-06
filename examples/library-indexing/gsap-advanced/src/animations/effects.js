import { gsap } from 'gsap';

// Registered effects are called later as `gsap.effects.fadeUp(targets, config)`.
export function registerEffects() {
  gsap.registerEffect({
    name: 'fadeUp',
    effect: (targets, config) => gsap.from(targets, { autoAlpha: 0, y: config.y, duration: config.duration }),
    defaults: { y: 24, duration: 0.5 },
    extendTimeline: true,
  });
}
