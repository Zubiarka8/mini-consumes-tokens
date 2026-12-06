export function PriceTag({ cents }: { cents: number }) {
  return <span>{new Intl.NumberFormat('en-IE', { style: 'currency', currency: 'EUR' }).format(cents / 100)}</span>;
}
