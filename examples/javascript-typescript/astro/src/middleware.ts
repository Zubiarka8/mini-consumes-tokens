import { defineMiddleware } from "astro:middleware";
import { userForSession } from "./lib/accounts.ts";
import { db } from "./lib/runtime.ts";

const PROTECTED = [
  "/account",
  "/orders",
  "/favorites",
  "/checkout",
  "/membership",
  "/admin",
];
const PUBLIC = ["/account/login", "/account/register"];

export const onRequest = defineMiddleware((context, next) => {
  const token = context.cookies.get("session")?.value;
  context.locals.user = token ? userForSession(db, token) : null;
  context.locals.cartToken = context.cookies.get("cart")?.value ?? null;
  const path = context.url.pathname.replace(/\/$/, "") || "/";
  const isProtected =
    PROTECTED.some(
      (prefix) => path === prefix || path.startsWith(`${prefix}/`),
    ) && !PUBLIC.includes(path);
  if (isProtected && !context.locals.user) {
    return context.redirect(
      `/account/login?next=${encodeURIComponent(context.url.pathname + context.url.search)}`,
    );
  }
  return next();
});
