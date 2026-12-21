// SvelteKit glue: guards, cookies and shared form actions over the domain modules.
import { error, fail, redirect } from "@sveltejs/kit";
import { createSession } from "./accounts.js";
import { addItem, cartFor, mergeGuestCart, newCartToken } from "./cart.js";
import { DomainError } from "./errors.js";
import { toggleFavorite } from "./favorites.js";
import { STAFF_ROLES } from "./shipping.js";

export const SESSION_COOKIE = "sid";
export const CART_COOKIE = "cart";
const COOKIE_OPTIONS = {
  path: "/",
  httpOnly: true,
  sameSite: "lax",
  maxAge: 60 * 60 * 24 * 30,
};

/** @param {import('@sveltejs/kit').RequestEvent} event */
export function requireUser({ locals, url }) {
  if (!locals.user)
    redirect(
      303,
      `/login?next=${encodeURIComponent(url.pathname + url.search)}`,
    );
  return locals.user;
}

export function requireStaff(event, roles = STAFF_ROLES) {
  const user = requireUser(event);
  if (!roles.includes(user.role)) error(403, "This page is for store staff.");
  return user;
}

/** Only same-site paths, so `next` cannot send a user to another origin. */
export function safeNext(url) {
  const next = url.searchParams.get("next") ?? "/";
  return next.startsWith("/") && !next.startsWith("//") ? next : "/";
}

/** The visitor's cart id; guests get a cookie token only when they first add something. */
export function currentCart({ locals, cookies }, create = false) {
  if (locals.user) return cartFor(locals.db, { userId: locals.user.id });
  let token = cookies.get(CART_COOKIE);
  if (!token) {
    if (!create) return null;
    token = newCartToken();
    cookies.set(CART_COOKIE, token, COOKIE_OPTIONS);
  }
  return cartFor(locals.db, { token });
}

export function startSession({ locals, cookies }, userId) {
  cookies.set(SESSION_COOKIE, createSession(locals.db, userId), COOKIE_OPTIONS);
  mergeGuestCart(locals.db, cookies.get(CART_COOKIE), userId);
  cookies.delete(CART_COOKIE, { path: "/" });
}

/** Runs an action body; domain errors become form failures, redirects and bugs pass through. */
export function attempt(work, values = {}) {
  try {
    return work();
  } catch (failure) {
    if (failure instanceof DomainError)
      return fail(failure.status, {
        message: failure.message,
        fields: failure.fields ?? {},
        values,
      });
    throw failure;
  }
}

/** Runs a load body; domain errors become the matching error page. */
export function orError(work) {
  try {
    return work();
  } catch (failure) {
    if (failure instanceof DomainError) error(failure.status, failure.message);
    throw failure;
  }
}

export const formNumber = (form, name, fallback = 0) =>
  Number(form.get(name) ?? fallback);

/** Actions shared by the catalog and product pages. */
export const catalogActions = {
  addToCart: async (event) => {
    const form = await event.request.formData();
    const productId = formNumber(form, "productId");
    return attempt(() => ({
      message: addItem(
        event.locals.db,
        currentCart(event, true),
        productId,
        formNumber(form, "quantity", 1),
        Boolean(event.locals.user?.plan),
      ),
    }));
  },
  toggleFavorite: async (event) => {
    const user = requireUser(event);
    const productId = formNumber(await event.request.formData(), "productId");
    return attempt(() => ({
      message: toggleFavorite(event.locals.db, user.id, productId)
        ? "Saved to favorites."
        : "Removed from favorites.",
    }));
  },
};
