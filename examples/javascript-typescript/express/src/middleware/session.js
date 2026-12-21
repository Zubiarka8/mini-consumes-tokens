import { activeMembership, userForSession } from "../domain/services.js";
import { cartSummary } from "../domain/services.js";
import { parseCookies } from "../web/http.js";

/**
 * Loads the signed-in user and the template locals every page needs: the user, the cart badge
 * count, the flash message from `?msg=` and the current path.
 */
export function loadSession(db) {
  return function sessionMiddleware(req, res, next) {
    req.cookies = parseCookies(req.headers.cookie);
    req.user = userForSession(db, req.cookies.sid);
    const cart = cartSummary(db, {
      user: req.user,
      guestToken: req.cookies.cart ?? null,
    });
    res.locals.user = req.user;
    res.locals.membership = activeMembership(db, req.user);
    res.locals.cartCount = cart.lines.reduce(
      (sum, line) => sum + line.quantity,
      0,
    );
    res.locals.message = typeof req.query.msg === "string" ? req.query.msg : "";
    res.locals.notice = typeof req.query.err === "string" ? req.query.err : "";
    res.locals.path = req.path;
    res.locals.error = "";
    res.locals.errors = {};
    next();
  };
}
