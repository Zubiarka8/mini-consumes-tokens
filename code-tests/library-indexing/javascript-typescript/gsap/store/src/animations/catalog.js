export function productTimeline(gsap, cards, options = {}) {
  const { duration = 0.4, stagger = 0.1 } = options;
  const timeline = gsap.timeline({ paused: true });
  timeline.from(cards, { opacity: 0, y: 16, duration, stagger });
  return timeline;
}
