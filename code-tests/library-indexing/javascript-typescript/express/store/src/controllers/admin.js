import {
  decideReturn,
  listCoupons,
  listProducts,
  listReturns,
  restock,
} from "../domain/services.js";
import { AppError } from "../domain/errors.js";
import { redirectWith, renderFailure } from "../web/http.js";

function adminPage(req, res, failure = null, values = {}, formName = "") {
  const db = req.app.locals.db;
  const page = {
    returns: listReturns(db, req.user, "requested"),
    coupons: listCoupons(db, req.user),
    products: allProducts(db, req.user),
    values,
    formName,
  };
  if (failure) return renderFailure(res, "admin", failure, page);
  res.render("admin", page);
}

// The restock select lists every product, not only the first catalog page.
function allProducts(db, user) {
  const { pages } = listProducts(db, {}, user);
  return Array.from(
    { length: pages },
    (_, index) => listProducts(db, { page: index + 1 }, user).items,
  ).flat();
}

export function showAdmin(req, res) {
  adminPage(req, res);
}

export function restockProduct(req, res) {
  const values = {
    slug: String(req.body.slug ?? ""),
    quantity: String(req.body.quantity ?? ""),
  };
  try {
    restock(req.app.locals.db, req.user, values.slug, values.quantity);
    redirectWith(res, "/admin", "Stock added.");
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    adminPage(req, res, failure, values, "restock");
  }
}

export function decide(req, res) {
  // A typo must not fall through to "reject": only the two named decisions change a return.
  const decision = String(req.body.decision ?? "");
  try {
    if (!["approve", "reject"].includes(decision))
      throw new AppError("Choose approve or reject.", 400);
    decideReturn(
      req.app.locals.db,
      req.user,
      Number(req.params.id),
      decision === "approve",
    );
    redirectWith(res, "/admin", `Return ${decision}d.`);
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    redirectWith(res, "/admin", failure.message, "err");
  }
}
