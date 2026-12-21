import { fail, redirect } from "@sveltejs/kit";
import { authenticate } from "#lib/server/accounts.js";
import { safeNext, startSession } from "#lib/server/web.js";

export function load({ locals, url }) {
  if (locals.user) redirect(303, safeNext(url));
}

export const actions = {
  default: async (event) => {
    const form = await event.request.formData();
    const email = String(form.get("email") ?? "");
    const user = authenticate(event.locals.db, email, form.get("password"));
    if (!user)
      return fail(400, {
        message: "Email or password is incorrect.",
        fields: {},
        values: { email },
      });
    startSession(event, user.id);
    redirect(303, safeNext(event.url));
  },
};
