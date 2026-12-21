import type { APIRoute } from "astro";
import { setFavorite } from "../../lib/catalog.ts";
import { integer, safeNext } from "../../lib/forms.ts";
import { db } from "../../lib/runtime.ts";
import { messageOf, statusOf, withMessage } from "../../lib/web.ts";

// JSON for the enhanced button, a redirect back for plain form posts.
export const POST: APIRoute = async ({ request, locals, redirect }) => {
  const wantsJson =
    request.headers.get("accept")?.includes("application/json") ?? false;
  const form = await request.formData();
  const next = safeNext(String(form.get("next") ?? ""), "/favorites");
  if (!locals.user) {
    return wantsJson
      ? Response.json({ error: "Log in to save favorites." }, { status: 401 })
      : redirect(`/account/login?next=${encodeURIComponent(next)}`, 303);
  }
  try {
    const favorite = setFavorite(
      db,
      locals.user.id,
      integer(form, "product_id"),
      form.get("favorite") === "1",
    );
    return wantsJson
      ? Response.json({ favorite })
      : redirect(
          withMessage(
            next,
            favorite ? "Saved to favorites." : "Removed from favorites.",
          ),
          303,
        );
  } catch (error) {
    const message = messageOf(error);
    return wantsJson
      ? Response.json({ error: message }, { status: statusOf(error) })
      : redirect(withMessage(next, message), 303);
  }
};
