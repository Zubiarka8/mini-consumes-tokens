import { gsap } from 'gsap';
import { staggerFor } from './timing.js';

function markDone(root) {
  root.classList.add('is-ready');
}

export function heroTimeline(root) {
  const cards = root.querySelectorAll('.card');
  const tl = gsap.timeline({ defaults: { ease: 'power2.out' }, onComplete: markDone, onCompleteParams: [root] });
  tl.from(root.querySelector('h1'), { y: 40, autoAlpha: 0 })
    .fadeUp(cards, { y: 16 }, '<0.2')
    .to(cards, { scale: 1.02, stagger: staggerFor(cards.length), yoyo: true, repeat: 1 });
  return tl;
}
