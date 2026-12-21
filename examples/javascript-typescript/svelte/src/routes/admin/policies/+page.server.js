import {
  activatePolicy,
  listPolicies,
  publishPolicy,
} from "#lib/server/index.js";
import { attempt, formNumber, requireStaff } from "#lib/server/web.js";

export function load(event) {
  requireStaff(event, ["manager"]);
  return { policies: listPolicies(event.locals.db) };
}

export const actions = {
  publish: async (event) => {
    const user = requireStaff(event, ["manager"]);
    const form = Object.fromEntries(await event.request.formData());
    return attempt(
      () => ({
        message:
          `Policy v${publishPolicy(event.locals.db, form, user).version} ` +
          "published and active for new orders.",
      }),
      form,
    );
  },
  activate: async (event) => {
    const user = requireStaff(event, ["manager"]);
    const policyId = formNumber(await event.request.formData(), "policyId");
    return attempt(() => {
      activatePolicy(event.locals.db, policyId, user);
      return { message: "Active policy changed for new orders." };
    });
  },
};
