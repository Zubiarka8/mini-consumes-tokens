import { CounterLabel } from "./CounterLabel";

/** Quantity stepper used on product and cart pages; never leaves 1..max. */
export function Counter({
  count,
  max,
  onChange,
}: {
  count: number;
  max: number;
  onChange: (count: number) => void;
}) {
  return (
    <span className="stepper d-inline-flex align-items-center gap-2">
      <button
        type="button"
        className="btn btn-outline-secondary"
        aria-label="Decrease quantity"
        disabled={count <= 1}
        onClick={() => onChange(count - 1)}
      >
        −
      </button>
      <CounterLabel count={count} />
      <button
        type="button"
        className="btn btn-outline-secondary"
        aria-label="Increase quantity"
        disabled={count >= max}
        onClick={() => onChange(count + 1)}
      >
        +
      </button>
    </span>
  );
}
