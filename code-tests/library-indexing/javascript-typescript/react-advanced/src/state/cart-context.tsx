import { createContext, useContext, useMemo, useReducer, type Dispatch, type ReactNode } from 'react';
import { cartReducer, cartTotal, type CartAction, type CartLine } from './cart-reducer.ts';

interface CartState {
  lines: CartLine[];
  total: number;
  dispatch: Dispatch<CartAction>;
}

const CartContext = createContext<CartState | null>(null);

export function CartProvider({ children }: { children: ReactNode }) {
  const [lines, dispatch] = useReducer(cartReducer, []);
  const value = useMemo(() => ({ lines, total: cartTotal(lines), dispatch }), [lines]);
  return <CartContext value={value}>{children}</CartContext>;
}

export function useCart(): CartState {
  const cart = useContext(CartContext);
  if (cart === null) throw new Error('useCart must be used inside <CartProvider>');
  return cart;
}
