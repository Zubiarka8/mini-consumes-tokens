import { gsap } from "./lib/gsap.js";

export function viaRelativeNamed(node) {
  return gsap.from(node, { x: 1 });
}
