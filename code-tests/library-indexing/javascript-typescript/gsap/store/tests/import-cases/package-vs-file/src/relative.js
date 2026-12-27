import gsap from "./lib/gsap.js";

export function viaRelative(node) {
  return gsap.from(node, { x: 1 });
}
