import { favoriteIds, listCategories } from "#lib/server/index.js";
import { listProducts } from "#lib/server/products.js";
import { catalogActions } from "#lib/server/web.js";

export function load({ url, locals }) {
  const params = url.searchParams;
  const filters = {
    q: params.get("q") ?? "",
    category: params.get("category") ?? "",
    inStock: params.has("in_stock"),
    sort: params.get("sort") ?? "name",
    page: Number(params.get("page") ?? 1),
  };
  return {
    filters,
    categories: listCategories(locals.db),
    catalog: listProducts(locals.db, filters),
    favorites: [...favoriteIds(locals.db, locals.user?.id)],
  };
}

export const actions = catalogActions;
