import {
  advanceShipment,
  cancelOrder,
  getOrder,
  listOrders,
  requestReturn,
  shipmentStatuses,
} from "../domain/services.js";
import { AppError } from "../domain/errors.js";
import { redirectWith, renderFailure } from "../web/http.js";

export function indexOrders(req, res) {
  const filter = {
    status: String(req.query.status ?? ""),
    q: String(req.query.q ?? ""),
  };
  const db = req.app.locals.db;
  const page = { filter, statuses: shipmentStatuses(), orders: [] };
  try {
    res.render("orders/index", {
      ...page,
      orders: listOrders(db, req.user, filter),
    });
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    renderFailure(res, "orders/index", failure, page);
  }
}

function orderPage(req, res, failure = null, locals = {}) {
  const order = getOrder(req.app.locals.db, req.user, Number(req.params.id));
  const page = { order, statuses: shipmentStatuses(), values: {}, ...locals };
  if (failure) return renderFailure(res, "orders/show", failure, page);
  res.render("orders/show", page);
}

export function showOrder(req, res) {
  orderPage(req, res);
}

// The three order forms re-render the detail page with their own errors and kept input.
function orderForm(req, res, action, success, values = {}, formName = "") {
  try {
    action();
    redirectWith(res, `/orders/${req.params.id}`, success);
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    orderPage(req, res, failure, { values, formName });
  }
}

export function cancel(req, res) {
  orderForm(
    req,
    res,
    () => cancelOrder(req.app.locals.db, req.user, Number(req.params.id)),
    "Order cancelled and refunded.",
    {},
    "cancel",
  );
}

export function returnItems(req, res) {
  const lines = Object.entries(req.body)
    .filter(([name]) => name.startsWith("qty_"))
    .map(([name, quantity]) => ({ itemId: Number(name.slice(4)), quantity }));
  const values = { ...req.body };
  orderForm(
    req,
    res,
    () =>
      requestReturn(req.app.locals.db, req.user, Number(req.params.id), {
        lines,
        reason: String(req.body.reason ?? ""),
      }),
    "Return requested.",
    values,
    "return",
  );
}

export function moveShipment(req, res) {
  orderForm(
    req,
    res,
    () =>
      advanceShipment(
        req.app.locals.db,
        req.user,
        Number(req.params.id),
        String(req.body.status ?? ""),
        String(req.body.note ?? ""),
      ),
    "Shipment updated.",
    { ...req.body },
    "shipment",
  );
}
