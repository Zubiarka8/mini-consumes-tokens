import gsap from "gsap";

export function viaControl(node) {
  return gsap.from(node, { x: 1 });
}
