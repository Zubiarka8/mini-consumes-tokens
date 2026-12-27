import gsap from "./lib/helpers.js";

export function viaPlain(node) {
  return gsap.from(node, { x: 1 });
}
