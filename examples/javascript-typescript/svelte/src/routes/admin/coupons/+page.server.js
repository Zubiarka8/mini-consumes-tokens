import { listCoupons, saveCoupon } from "#lib/server/index.js";
import { attempt, requireStaff } from "#lib/server/web.js";

export function load(event) {
  requireStaff(event, ["manager"]);
  return {
    coupons: listCoupons(event.locals.db),
    saved: event.url.searchParams.get("saved") ?? "",
  };
}

export const actions = {
  create: async (event) => {
    const user = requireStaff(event, ["manager"]);
    const form = Object.fromEntries(await event.request.formData());
    return attempt(() => {
      saveCoupon(event.locals.db, form, user);
      return {
        message: `Coupon ${String(form.code).trim().toUpperCase()} created.`,
      };
    }, form);
  },
};
