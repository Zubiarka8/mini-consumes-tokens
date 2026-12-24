import { gsap as motion } from "gsap";

export function viaAliased(node) {
  return motion.from(node, { x: 1 });
}
