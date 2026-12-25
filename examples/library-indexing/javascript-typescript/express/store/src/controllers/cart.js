import {
  addToCart,
  cartSummary,
  emptyCart,
  removeCartLine,
  updateCartLine,
} from "../domain/services.js";
import { AppError } from "../domain/errors.js";
import { couponError } from "../shared/validation.js";
import {
  cartOwner,
  redirectWith,
  safeNext,
  setLongCookie,
} from "../web/http.js";

export function showCart(req, res) {
  const coupon = String(req.query.coupon ?? "");
  const invalid = couponError(coupon);
  const summary = cartSummary(
    req.app.locals.db,
    cartOwner(req),
    invalid ? "" : coupon,
  );
  const message = invalid || summary.coupon_error;
  res.status(invalid ? 400 : 200).render("cart", {
    summary,
    coupon,
    errors: message ? { coupon: message } : {},
    error: message ? "Please fix the highlighted fields." : "",
  });
}

// Cart failures (stock, members-only, bad quantity) redirect back with a visible notice.
function cartAction(req, res, action, success) {
  const next = safeNext(req.body.next, "/cart");
  try {
    const message = action();
    redirectWith(res, next, success ?? message);
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    redirectWith(res, next, failure.message, "err");
  }
}

export function addItem(req, res) {
  cartAction(req, res, () => {
    const { cart, message } = addToCart(
      req.app.locals.db,
      cartOwner(req),
      String(req.body.slug ?? ""),
      req.body.quantity ?? "1",
    );
    if (cart.guest_token) setLongCookie(res, "cart", cart.guest_token, 30);
    return message;
  });
}

export function updateItem(req, res) {
  cartAction(
    req,
    res,
    () =>
      updateCartLine(
        req.app.locals.db,
        cartOwner(req),
        req.params.slug,
        req.body.quantity,
      ),
    "Cart updated.",
  );
}

export function removeItem(req, res) {
  cartAction(
    req,
    res,
    () => removeCartLine(req.app.locals.db, cartOwner(req), req.params.slug),
    "Item removed.",
  );
}

export function clearCart(req, res) {
  cartAction(
    req,
    res,
    () => emptyCart(req.app.locals.db, cartOwner(req)),
    "Cart emptied.",
  );
}
