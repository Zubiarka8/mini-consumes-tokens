import { getDb, getSessionUser } from "#lib/server/index.js";
import { SESSION_COOKIE } from "#lib/server/web.js";

/** @type {import('@sveltejs/kit').Handle} */
export async function handle({ event, resolve }) {
  event.locals.db = getDb();
  event.locals.user = getSessionUser(
    event.locals.db,
    event.cookies.get(SESSION_COOKIE),
  );
  return resolve(event);
}
