// Re-export module: routes import the domain from one place.
export * from "./accounts.js";
export * from "./cart.js";
export { placeOrder } from "./checkout.js";
export {
  couponFormValues,
  findValidCoupon,
  getCoupon,
  listCoupons,
  saveCoupon,
} from "./coupons.js";
export { getDb, openDatabase, transaction } from "./db.js";
export * from "./errors.js";
export * from "./favorites.js";
export { restock, stockMovements } from "./inventory.js";
export { Outbox } from "./mail.js";
export { getMembership, joinPlan, listPlans } from "./membership.js";
export { cancelOrder, getOrder, listOrders, searchOrders } from "./orders.js";
export { DECLINED_CARD, SimulatedGateway } from "./payments.js";
export { quote } from "./pricing.js";
export { findProduct, listCategories, listProducts } from "./products.js";
export {
  activatePolicy,
  activePolicy,
  decideReturn,
  listPolicies,
  pendingReturns,
  publishPolicy,
  requestReturn,
  returnableQuantities,
} from "./returns.js";
export { STAFF_ROLES, TRANSITIONS, advanceShipment } from "./shipping.js";
