import { gsap } from "gsap";

export function viaNamed(node) {
  return gsap.from(node, { x: 1 });
}
