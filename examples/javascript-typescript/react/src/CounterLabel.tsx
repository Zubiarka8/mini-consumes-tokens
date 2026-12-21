export function CounterLabel({ count }: { count: number }) {
  return <output aria-live="polite">{count}</output>;
}
