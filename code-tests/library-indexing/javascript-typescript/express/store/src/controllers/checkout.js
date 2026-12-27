import { randomUUID } from "node:crypto";
import { cartSummary, listAddresses, placeOrder } from "../domain/services.js";
import { AppError } from "../domain/errors.js";
import { cardNumberError, couponError } from "../shared/validation.js";
import { cartOwner, redirectWith, renderFailure } from "../web/http.js";

function checkoutPage(req, res, values, failure = null) {
  const db = req.app.locals.db;
  const coupon = couponError(values.coupon) ? "" : values.coupon;
  const page = {
    summary: cartSummary(db, cartOwner(req), coupon),
    addresses: listAddresses(db, req.user),
    values,
  };
  if (failure) return renderFailure(res, "checkout", failure, page);
  res.render("checkout", page);
}

export function showCheckout(req, res) {
  checkoutPage(req, res, {
    coupon: String(req.query.coupon ?? ""),
    address_id: "",
    idempotency_key: randomUUID(),
  });
}

export function submitOrder(req, res) {
  const db = req.app.locals.db;
  const values = {
    coupon: String(req.body.coupon ?? ""),
    address_id: String(req.body.address_id ?? ""),
    idempotency_key: String(req.body.idempotency_key ?? ""),
  };
  try {
    const errors = {};
    if (!values.address_id) errors.address_id = "Choose a shipping address.";
    const card = cardNumberError(req.body.card_number);
    if (card) errors.card_number = card;
    const coupon = couponError(values.coupon);
    if (coupon) errors.coupon = coupon;
    if (Object.keys(errors).length)
      throw new AppError("Please fix the highlighted fields.", 400, errors);
    const { order } = placeOrder(db, req.user, {
      addressId: Number(values.address_id),
      cardNumber: req.body.card_number,
      couponCode: values.coupon,
      idempotencyKey: values.idempotency_key,
    });
    redirectWith(res, `/orders/${order.id}`, `Order ${order.number} placed.`);
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    // The card number is never echoed back.
    checkoutPage(req, res, values, failure);
  }
}
