import { error } from "@sveltejs/kit";
import { favoriteIds, findProduct } from "#lib/server/index.js";
import { catalogActions } from "#lib/server/web.js";

export function load({ params, locals }) {
  const product = findProduct(locals.db, params.id);
  if (!product) error(404, "This product does not exist.");
  return {
    product,
    favorite: favoriteIds(locals.db, locals.user?.id).has(product.id),
  };
}

export const actions = catalogActions;
