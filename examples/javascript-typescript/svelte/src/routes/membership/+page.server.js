import { getMembership, joinPlan, listPlans } from "#lib/server/index.js";
import { attempt, requireUser } from "#lib/server/web.js";

export function load({ locals }) {
  return {
    plans: listPlans(locals.db),
    current: getMembership(locals.db, locals.user?.id),
  };
}

export const actions = {
  join: async (event) => {
    const user = requireUser(event);
    const form = Object.fromEntries(await event.request.formData());
    return attempt(() => ({
      message: `Welcome to ${joinPlan(event.locals.db, user.id, form.plan, form.card).name}.`,
    }));
  },
};
