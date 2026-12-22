import gsap from "gsap";

/**
 * Svelte action: a short slide-and-fade for the toast when it appears.
 * Motion runs only while `prefers-reduced-motion` is not `reduce`; otherwise the
 * element is shown as is. `mm.revert()` on destroy kills a running tween and restores
 * inline styles, so a toast removed mid-animation leaves nothing behind.
 */
export function popIn(node) {
  const mm = gsap.matchMedia();
  mm.add("(prefers-reduced-motion: no-preference)", () => {
    gsap.from(node, { y: 16, opacity: 0, duration: 0.25, ease: "power2.out" });
  });
  return { destroy: () => mm.revert() };
}
