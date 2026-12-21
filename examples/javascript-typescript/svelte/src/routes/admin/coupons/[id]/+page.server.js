import { redirect } from "@sveltejs/kit";
import { couponFormValues, getCoupon, saveCoupon } from "#lib/server/index.js";
import { attempt, orError, requireStaff } from "#lib/server/web.js";

export function load(event) {
  requireStaff(event, ["manager"]);
  const coupon = orError(() =>
    getCoupon(event.locals.db, Number(event.params.id)),
  );
  return {
    coupon: { id: coupon.id, code: coupon.code },
    values: couponFormValues(coupon),
  };
}

export const actions = {
  default: async (event) => {
    const user = requireStaff(event, ["manager"]);
    const form = Object.fromEntries(await event.request.formData());
    return attempt(() => {
      saveCoupon(event.locals.db, form, user, Number(event.params.id));
      redirect(
        303,
        `/admin/coupons?saved=${encodeURIComponent(String(form.code).trim().toUpperCase())}`,
      );
    }, form);
  },
};
