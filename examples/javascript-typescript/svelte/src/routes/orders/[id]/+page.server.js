import {
  cancelOrder,
  getOrder,
  requestReturn,
  returnableQuantities,
} from "#lib/server/index.js";
import { attempt, orError, requireUser } from "#lib/server/web.js";

export function load(event) {
  const user = requireUser(event);
  const order = orError(() =>
    getOrder(event.locals.db, Number(event.params.id), user),
  );
  return {
    order,
    open: Object.fromEntries(returnableQuantities(event.locals.db, order.id)),
    placed: event.url.searchParams.has("placed"),
  };
}

export const actions = {
  cancel: async (event) => {
    const user = requireUser(event);
    return attempt(() => {
      cancelOrder(event.locals.db, Number(event.params.id), user);
      return { message: "Order cancelled and refunded." };
    });
  },
  requestReturn: async (event) => {
    const user = requireUser(event);
    const form = await event.request.formData();
    const quantities = Object.fromEntries(
      [...form]
        .filter(([key]) => key.startsWith("line-"))
        .map(([key, value]) => [Number(key.slice(5)), Number(value)]),
    );
    return attempt(() => {
      const { refund } = requestReturn(
        event.locals.db,
        Number(event.params.id),
        user,
        quantities,
        String(form.get("reason") ?? ""),
      );
      return {
        message:
          "Return requested. Expected refund: " +
          `${(refund / 100).toFixed(2)} EUR after approval.`,
      };
    });
  },
};
