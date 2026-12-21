import { redirect } from "@sveltejs/kit";
import { deleteSession } from "#lib/server/accounts.js";
import { SESSION_COOKIE } from "#lib/server/web.js";

export function POST({ locals, cookies }) {
  deleteSession(locals.db, cookies.get(SESSION_COOKIE));
  cookies.delete(SESSION_COOKIE, { path: "/" });
  redirect(303, "/");
}
