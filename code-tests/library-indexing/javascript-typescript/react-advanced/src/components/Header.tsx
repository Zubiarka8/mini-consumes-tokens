import { Link } from 'react-router';
import { useCart } from '../state/cart-context.tsx';
import { formatPrice } from './format.ts';

export function Header() {
  const { lines, total } = useCart();
  return (
    <header>
      <Link to="/">Shop</Link>
      <span>
        {lines.length} items, {formatPrice(total)}
      </span>
    </header>
  );
}
