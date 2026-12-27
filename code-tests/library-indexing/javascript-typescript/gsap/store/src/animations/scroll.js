import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { durationFor } from './timing.js';

gsap.registerPlugin(ScrollTrigger);

export function revealSections(sections) {
  sections.forEach((section) => {
    gsap.effects.fadeUp(section, { duration: durationFor(section.offsetHeight) });
    ScrollTrigger.create({ trigger: section, start: 'top 80%', onEnter: () => section.classList.add('seen') });
  });
}
