// Re-export module: Nuxt auto-imports server/utils, so these names reach routes
// without import statements.
export { isoNow, transaction, useDb } from "../lib/db.ts";
export {
  ForbiddenError,
  NotFoundError,
  PaymentDeclined,
  rejectInvalid,
  StoreError,
} from "../lib/errors.ts";
export {
  addAddress,
  listAddresses,
  login,
  logout,
  registerUser,
  requireRole,
  setDefaultAddress,
  updateProfile,
  userForSession,
} from "../lib/accounts.ts";
export {
  addFavorite,
  favoriteIds,
  findProduct,
  listCategories,
  listFavorites,
  listProducts,
  removeFavorite,
} from "../lib/catalog.ts";
export { listStock, restock } from "../lib/inventory.ts";
export {
  addToCart,
  cartFor,
  cartLines,
  emptyCart,
  mergeGuestCart,
  setCartItem,
} from "../lib/cart.ts";
export { joinPlan, listPlans, planFor, quote } from "../lib/pricing.ts";
export {
  advanceShipment,
  cancelOrder,
  checkout,
  decideReturn,
  listAdminOrders,
  listOrders,
  listPendingReturns,
  orderForViewer,
  requestReturn,
} from "../lib/orders.ts";
export {
  activatePolicy,
  createPolicy,
  listCoupons,
  listPolicies,
  saveCoupon,
  setCouponActive,
} from "../lib/admin.ts";
export type { User } from "../lib/accounts.ts";
