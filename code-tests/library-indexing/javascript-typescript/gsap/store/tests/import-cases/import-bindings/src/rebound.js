import { TweenMax as gsap } from "gsap";

export function viaRebound(node) {
  return gsap.from(node, { x: 1 });
}
