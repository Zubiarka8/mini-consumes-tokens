export function staggerFor(count) {
  return Math.min(0.08, 0.6 / Math.max(count, 1));
}

export function durationFor(distance, speed = 800) {
  return Math.max(0.2, distance / speed);
}
