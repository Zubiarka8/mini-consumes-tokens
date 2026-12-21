import { cartCount } from "#lib/server/cart.js";
import { currentCart } from "#lib/server/web.js";

export function load(event) {
  const cartId = currentCart(event);
  return {
    user: event.locals.user,
    cartCount: cartId ? cartCount(event.locals.db, cartId) : 0,
  };
}
