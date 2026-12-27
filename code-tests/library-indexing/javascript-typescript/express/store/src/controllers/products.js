import {
  getProduct,
  listCategories,
  listFavorites,
  listProducts,
  setFavorite,
} from "../domain/services.js";
import { SEARCH_MAX } from "../shared/validation.js";
import { redirectWith, safeNext } from "../web/http.js";

export function home(req, res) {
  const { items } = listProducts(req.app.locals.db, {}, req.user);
  res.render("home", { products: items.slice(0, 3) });
}

export function indexProducts(req, res) {
  const db = req.app.locals.db;
  const query = {
    q: String(req.query.q ?? ""),
    category: String(req.query.category ?? ""),
    inStock: req.query.in_stock === "1",
    sort: String(req.query.sort ?? "name"),
    page: String(req.query.page ?? "1"),
  };
  const errors = {};
  if (query.q.trim().length > SEARCH_MAX)
    errors.q = `Use at most ${SEARCH_MAX} characters.`;
  const failed = Object.keys(errors).length > 0;
  const result = listProducts(
    db,
    failed ? { ...query, q: "" } : query,
    req.user,
  );
  res.status(failed ? 400 : 200).render("products/index", {
    ...result,
    query,
    errors,
    error: failed ? "Please fix the highlighted fields." : "",
    categories: listCategories(db),
  });
}

export function showProduct(req, res) {
  const product = getProduct(req.app.locals.db, req.params.slug, req.user);
  const requested = Number.parseInt(String(req.query.image ?? "0"), 10);
  // An out-of-range ?image= falls back to the first photo.
  const image = product.images[requested] ? requested : 0;
  res.render("products/show", { product, image });
}

export function indexFavorites(req, res) {
  res.render("products/favorites", {
    products: listFavorites(req.app.locals.db, req.user),
  });
}

export function toggleFavorite(req, res) {
  const favorite = req.body.favorite === "1";
  const next = safeNext(req.body.next, "/favorites");
  setFavorite(req.app.locals.db, req.user, req.params.slug, favorite);
  redirectWith(
    res,
    next,
    favorite ? "Saved to favorites." : "Removed from favorites.",
  );
}
