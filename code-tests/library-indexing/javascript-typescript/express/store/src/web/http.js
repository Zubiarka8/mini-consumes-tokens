// Small helpers shared by the controllers: cookies, flash messages and form rendering.
import { AppError } from "../domain/errors.js";

export const COOKIE_OPTIONS = {
  httpOnly: true,
  sameSite: "lax",
  path: "/",
};
const DAY_MS = 86_400_000;

// A broken percent-escape is the client's fault: 400, naming the cookie so it can be dropped.
function decodeCookie(name, value) {
  try {
    return decodeURIComponent(value);
  } catch {
    throw new AppError("That request could not be understood.", 400, {
      cookie: name,
    });
  }
}

export function parseCookies(header = "") {
  return Object.fromEntries(
    header
      .split(";")
      .map((part) => part.trim().split("="))
      .filter(([key]) => key)
      .map(([key, ...rest]) => [key, decodeCookie(key, rest.join("="))]),
  );
}

export function setLongCookie(res, name, value, days) {
  res.cookie(name, value, { ...COOKIE_OPTIONS, maxAge: days * DAY_MS });
}

// Only same-site relative paths are followed after login or a form post.
export function safeNext(value, fallback = "/") {
  return typeof value === "string" &&
    value.startsWith("/") &&
    !value.startsWith("//") &&
    !value.startsWith("/\\")
    ? value
    : fallback;
}

// `msg` is a success notice, `err` a failure notice; both render on the next page.
export function withMessage(path, message, kind = "msg") {
  const separator = path.includes("?") ? "&" : "?";
  return `${path}${separator}${kind}=${encodeURIComponent(message)}`;
}

export function redirectWith(res, path, message, kind = "msg") {
  res.redirect(303, message ? withMessage(path, message, kind) : path);
}

export function cartOwner(req) {
  return { user: req.user, guestToken: req.cookies.cart ?? null };
}

/**
 * Re-renders a form page after a rejected submission. The status comes from the domain error,
 * `errors` carries per-field messages and `values` keeps the non-sensitive input.
 */
export function renderFailure(res, view, failure, locals = {}) {
  const status = failure.status ?? 400;
  const errors = failure.details ?? {};
  res.status(status).render(view, {
    ...locals,
    status,
    error: failure.message,
    errors,
  });
}
