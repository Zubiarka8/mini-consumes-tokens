import { redirect } from "@sveltejs/kit";
import { register } from "#lib/server/accounts.js";
import { attempt, safeNext, startSession } from "#lib/server/web.js";

export function load({ locals }) {
  if (locals.user) redirect(303, "/account");
}

export const actions = {
  default: async (event) => {
    const form = Object.fromEntries(await event.request.formData());
    const values = { email: form.email, name: form.name };
    return attempt(() => {
      startSession(event, register(event.locals.db, form));
      redirect(303, safeNext(event.url));
    }, values);
  },
};
