"use server";

import { cookies } from "next/headers";
import { forbidden, redirect } from "next/navigation";
import {
  isMember,
  login,
  logout,
  register,
  updateProfile,
} from "../lib/auth.ts";
import {
  addAddress,
  joinMembership,
  setDefaultAddress,
} from "../lib/account.ts";
import {
  activatePolicy,
  createCoupon,
  createPolicy,
  restock,
  setCouponActive,
} from "../lib/admin.ts";
import {
  addToCart,
  emptyCart,
  mergeGuestCart,
  removeFromCart,
  setQuantity,
} from "../lib/cart.ts";
import { toggleFavorite } from "../lib/catalog.ts";
import { getDb } from "../lib/db.ts";
import { StoreError } from "../lib/errors.ts";
import {
  advanceShipment,
  cancelOrder,
  canViewOrder,
  checkout,
  decideReturn,
  getOrder,
  requestReturn,
  type OrderStatus,
} from "../lib/orders.ts";
import {
  COOKIE_OPTIONS,
  GUEST_CART_COOKIE,
  SESSION_COOKIE,
  currentCartId,
  currentUser,
  requireRole,
  requireUser,
} from "../lib/session.ts";

type Outcome = string | { to: string; notice: string };

function text(form: FormData, key: string): string {
  const value = form.get(key);
  return typeof value === "string" ? value : "";
}

function int(form: FormData, key: string): number {
  return Number(text(form, key) || Number.NaN);
}

// Only same-site paths, so a crafted `back` or `next` field cannot redirect off the shop.
function localPath(path: string, fallback: string = "/"): string {
  return path.startsWith("/") &&
    !path.startsWith("//") &&
    !path.startsWith("/\\")
    ? path
    : fallback;
}

function withMessage(
  path: string,
  kind: "notice" | "error",
  message: string,
): string {
  const url = new URL(path, "http://shop.local");
  url.searchParams.delete("notice");
  url.searchParams.delete("error");
  url.searchParams.set(kind, message);
  return `${url.pathname}${url.search}`;
}

async function attempt(
  form: FormData,
  work: () => Outcome | Promise<Outcome>,
): Promise<never> {
  const back = localPath(text(form, "back"));
  let target: string;
  try {
    const outcome = await work();
    target =
      typeof outcome === "string"
        ? withMessage(back, "notice", outcome)
        : withMessage(localPath(outcome.to), "notice", outcome.notice);
  } catch (error) {
    if (!(error instanceof StoreError)) throw error;
    target = withMessage(back, "error", error.message);
  }
  redirect(target);
}

async function startSession(token: string, userId: number): Promise<void> {
  const store = await cookies();
  store.set(SESSION_COOKIE, token, COOKIE_OPTIONS);
  const guest = store.get(GUEST_CART_COOKIE)?.value;
  if (guest) {
    mergeGuestCart(getDb(), guest, userId);
    store.delete(GUEST_CART_COOKIE);
  }
}

export async function registerAction(form: FormData) {
  await attempt(form, async () => {
    const db = getDb();
    const user = register(db, {
      email: text(form, "email"),
      name: text(form, "name"),
      password: text(form, "password"),
    });
    await startSession(
      login(db, user.email, text(form, "password")).token,
      user.id,
    );
    return {
      to: "/account",
      notice: `Welcome, ${user.name}. Add a delivery address to check out.`,
    };
  });
}

export async function loginAction(form: FormData) {
  await attempt(form, async () => {
    const { token, user } = login(
      getDb(),
      text(form, "email"),
      text(form, "password"),
    );
    await startSession(token, user.id);
    return {
      to: localPath(text(form, "next"), "/account"),
      notice: `Signed in as ${user.email}.`,
    };
  });
}

export async function logoutAction() {
  const store = await cookies();
  const token = store.get(SESSION_COOKIE)?.value;
  if (token) logout(getDb(), token);
  store.delete(SESSION_COOKIE);
  redirect("/?notice=Signed%20out.");
}

export async function addToCartAction(form: FormData) {
  await attempt(form, async () => {
    const user = await currentUser();
    const cartId = (await currentCartId(true))!;
    return addToCart(
      getDb(),
      cartId,
      int(form, "productId"),
      int(form, "quantity") || 1,
      isMember(user),
    );
  });
}

export async function updateCartAction(form: FormData) {
  await attempt(form, async () => {
    const cartId = await currentCartId();
    if (cartId !== null)
      setQuantity(
        getDb(),
        cartId,
        int(form, "productId"),
        int(form, "quantity"),
      );
    return "Cart updated.";
  });
}

export async function removeFromCartAction(form: FormData) {
  await attempt(form, async () => {
    const cartId = await currentCartId();
    if (cartId !== null)
      removeFromCart(getDb(), cartId, int(form, "productId"));
    return "Item removed.";
  });
}

export async function emptyCartAction(form: FormData) {
  await attempt(form, async () => {
    const cartId = await currentCartId();
    if (cartId !== null) emptyCart(getDb(), cartId);
    return "Cart emptied.";
  });
}

export async function toggleFavoriteAction(form: FormData) {
  await attempt(form, async () => {
    const user = await requireUser(localPath(text(form, "back")));
    return toggleFavorite(getDb(), user.id, int(form, "productId"))
      ? "Saved to favorites."
      : "Removed from favorites.";
  });
}

export async function updateProfileAction(form: FormData) {
  await attempt(form, async () => {
    updateProfile(
      getDb(),
      (await requireUser("/account")).id,
      text(form, "name"),
    );
    return "Profile saved.";
  });
}

export async function addAddressAction(form: FormData) {
  await attempt(form, async () => {
    const user = await requireUser("/account");
    addAddress(
      getDb(),
      user.id,
      {
        label: text(form, "label"),
        line1: text(form, "line1"),
        city: text(form, "city"),
        postal_code: text(form, "postal_code"),
      },
      text(form, "default") === "on",
    );
    return "Address added.";
  });
}

export async function setDefaultAddressAction(form: FormData) {
  await attempt(form, async () => {
    setDefaultAddress(
      getDb(),
      (await requireUser("/account")).id,
      int(form, "addressId"),
    );
    return "Default address changed.";
  });
}

export async function joinMembershipAction(form: FormData) {
  await attempt(form, async () => {
    const plan = joinMembership(
      getDb(),
      (await requireUser("/account")).id,
      text(form, "plan"),
      text(form, "card"),
    );
    return `You are now a ${plan.name} member.`;
  });
}

export async function checkoutAction(form: FormData) {
  await attempt(form, async () => {
    const user = await requireUser("/cart");
    const { orderId, replay } = checkout(getDb(), {
      userId: user.id,
      addressId: int(form, "addressId"),
      couponCode: text(form, "coupon"),
      cardNumber: text(form, "card"),
      idempotencyKey: text(form, "idempotencyKey"),
    });
    return {
      to: `/orders/${orderId}`,
      notice: replay
        ? "This order was already placed; nothing was charged twice."
        : "Order placed. The confirmation email is in the local outbox.",
    };
  });
}

async function orderFor(form: FormData) {
  const user = await requireUser("/orders");
  const order = getOrder(getDb(), int(form, "orderId"));
  if (!order || !canViewOrder(user, order)) forbidden();
  return { user, order };
}

export async function cancelOrderAction(form: FormData) {
  await attempt(form, async () => {
    const { order } = await orderFor(form);
    cancelOrder(getDb(), order.id);
    return "Order cancelled and refunded in full.";
  });
}

export async function requestReturnAction(form: FormData) {
  await attempt(form, async () => {
    const { user, order } = await orderFor(form);
    if (order.user_id !== user.id) forbidden();
    const quantities = new Map(
      order.lines.map((line) => [line.id, int(form, `qty-${line.id}`) || 0]),
    );
    requestReturn(getDb(), order.id, quantities);
    return "Return requested. The refund is paid once the shop approves it.";
  });
}

export async function advanceShipmentAction(form: FormData) {
  await attempt(form, async () => {
    await requireRole(["support", "manager"], "/admin");
    advanceShipment(
      getDb(),
      int(form, "orderId"),
      text(form, "to") as OrderStatus,
    );
    return "Shipment updated.";
  });
}

export async function restockAction(form: FormData) {
  await attempt(form, async () => {
    await requireRole(["manager"], "/admin");
    restock(getDb(), int(form, "productId"), int(form, "quantity"));
    return "Stock added.";
  });
}

export async function decideReturnAction(form: FormData) {
  await attempt(form, async () => {
    await requireRole(["manager"], "/admin");
    const approve = text(form, "decision") === "approve";
    decideReturn(getDb(), int(form, "returnId"), approve);
    return approve ? "Return approved and refunded." : "Return rejected.";
  });
}

export async function createCouponAction(form: FormData) {
  await attempt(form, async () => {
    await requireRole(["manager"], "/admin");
    const limit = text(form, "usageLimit");
    const endsAt = text(form, "endsAt");
    createCoupon(getDb(), {
      code: text(form, "code"),
      kind: text(form, "kind"),
      value: int(form, "value"),
      minSubtotalCents: Math.round(
        Number(text(form, "minSubtotal") || 0) * 100,
      ),
      membersOnly: text(form, "membersOnly") === "on",
      usageLimit: limit ? Number(limit) : null,
      endsAt: endsAt ? `${endsAt}T23:59:59.000Z` : null,
    });
    return "Coupon created.";
  });
}

export async function toggleCouponAction(form: FormData) {
  await attempt(form, async () => {
    await requireRole(["manager"], "/admin");
    setCouponActive(
      getDb(),
      int(form, "couponId"),
      text(form, "active") === "1",
    );
    return "Coupon updated.";
  });
}

export async function createPolicyAction(form: FormData) {
  await attempt(form, async () => {
    await requireRole(["manager"], "/admin");
    createPolicy(getDb(), int(form, "windowDays"), int(form, "feePercent"));
    return "New return policy version is now active for new orders.";
  });
}

export async function activatePolicyAction(form: FormData) {
  await attempt(form, async () => {
    await requireRole(["manager"], "/admin");
    activatePolicy(getDb(), int(form, "policyId"));
    return "Return policy activated for new orders.";
  });
}
