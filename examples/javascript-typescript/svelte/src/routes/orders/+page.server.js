import { listOrders } from "#lib/server/orders.js";
import { requireUser } from "#lib/server/web.js";

export function load(event) {
  return { orders: listOrders(event.locals.db, requireUser(event).id) };
}
