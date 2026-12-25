import { gsap as motion } from "./lib/gsap.js";

export function viaRelativeAliased(node) {
  return motion.from(node, { x: 1 });
}
