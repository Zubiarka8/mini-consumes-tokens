import { listFavorites } from "#lib/server/favorites.js";
import { catalogActions, requireUser } from "#lib/server/web.js";

export function load(event) {
  return { favorites: listFavorites(event.locals.db, requireUser(event).id) };
}

export const actions = catalogActions;
