import {
  TRANSITIONS,
  advanceShipment,
  cancelOrder,
  decideReturn,
  listProducts,
  pendingReturns,
  restock,
  searchOrders,
} from "#lib/server/index.js";
import { attempt, formNumber, requireStaff } from "#lib/server/web.js";

export function load(event) {
  const user = requireStaff(event);
  const { db } = event.locals;
  const filters = {
    q: event.url.searchParams.get("q") ?? "",
    status: event.url.searchParams.get("status") ?? "",
  };
  const manager = user.role === "manager";
  return {
    filters,
    manager,
    transitions: TRANSITIONS,
    orders: searchOrders(db, filters),
    returns: manager ? pendingReturns(db) : [],
    products: manager ? listProducts(db, {}, 100).items : [],
  };
}

export const actions = {
  advance: async (event) => {
    const user = requireStaff(event);
    const form = await event.request.formData();
    return attempt(() => {
      const status = String(form.get("status"));
      if (status === "cancelled")
        cancelOrder(event.locals.db, formNumber(form, "orderId"), user);
      else
        advanceShipment(
          event.locals.db,
          formNumber(form, "orderId"),
          status,
          user,
        );
      return {
        message: `Order #${form.get("orderId")} is now ${status.replace("_", " ")}.`,
      };
    });
  },
  restock: async (event) => {
    requireStaff(event, ["manager"]);
    const form = await event.request.formData();
    return attempt(() => {
      restock(
        event.locals.db,
        formNumber(form, "productId"),
        formNumber(form, "quantity"),
      );
      return { message: "Stock updated." };
    });
  },
  decide: async (event) => {
    const user = requireStaff(event, ["manager"]);
    const form = await event.request.formData();
    return attempt(() => {
      decideReturn(
        event.locals.db,
        formNumber(form, "returnId"),
        form.get("decision") === "approve",
        user,
      );
      return {
        message:
          `Return #${form.get("returnId")} ` +
          `${form.get("decision") === "approve" ? "approved" : "rejected"}.`,
      };
    });
  },
};
