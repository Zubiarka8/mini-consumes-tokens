import { randomUUID } from "node:crypto";
import { redirect } from "@sveltejs/kit";
import {
  CouponError,
  clearCart,
  findValidCoupon,
  getCartLines,
  getMembership,
  listAddresses,
  placeOrder,
  quote,
  removeItem,
  setQuantity,
} from "#lib/server/index.js";
import {
  attempt,
  currentCart,
  formNumber,
  requireUser,
} from "#lib/server/web.js";

export function load(event) {
  const { locals, url } = event;
  const cartId = currentCart(event);
  const lines = cartId ? getCartLines(locals.db, cartId) : [];
  const plan = getMembership(locals.db, locals.user?.id);
  const couponCode = url.searchParams.get("coupon")?.trim() ?? "";
  let coupon = null;
  let couponError = "";
  if (couponCode) {
    try {
      const subtotal = lines.reduce((sum, line) => sum + line.line_cents, 0);
      coupon = findValidCoupon(locals.db, couponCode, {
        userId: locals.user?.id,
        subtotal,
        member: Boolean(plan),
      });
    } catch (failure) {
      if (!(failure instanceof CouponError)) throw failure;
      couponError = failure.message;
    }
  }
  return {
    lines,
    plan,
    couponCode,
    couponError,
    coupon: coupon && { code: coupon.code },
    totals: quote(lines, { plan, coupon }),
    addresses: locals.user
      ? listAddresses(locals.db, locals.user.id).map((address) => ({
          ...address,
        }))
      : [],
    checkoutKey: randomUUID(),
  };
}

const member = (event) => Boolean(event.locals.user?.plan);

export const actions = {
  update: async (event) => {
    const form = await event.request.formData();
    return attempt(() => {
      setQuantity(
        event.locals.db,
        currentCart(event, true),
        formNumber(form, "productId"),
        formNumber(form, "quantity"),
        member(event),
      );
      return { message: "Cart updated." };
    });
  },
  remove: async (event) => {
    const form = await event.request.formData();
    removeItem(
      event.locals.db,
      currentCart(event, true),
      formNumber(form, "productId"),
    );
    return { message: "Item removed." };
  },
  empty: async (event) => {
    clearCart(event.locals.db, currentCart(event, true));
    return { message: "Cart emptied." };
  },
  checkout: async (event) => {
    const user = requireUser(event);
    const form = Object.fromEntries(await event.request.formData());
    return attempt(() => {
      const { orderId } = placeOrder(event.locals.db, {
        user,
        cartId: currentCart(event),
        couponCode: form.coupon,
        card: form.card,
        idempotencyKey: form.checkoutKey,
        addressId: Number(form.addressId),
      });
      redirect(303, `/orders/${orderId}?placed=1`);
    });
  },
};
