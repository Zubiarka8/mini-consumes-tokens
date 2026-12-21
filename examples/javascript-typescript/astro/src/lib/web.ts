import type { AstroCookies } from "astro";
import { newCartToken, type CartOwner } from "./cart.ts";
import { StoreError } from "./errors.ts";

export const COOKIE = {
  path: "/",
  httpOnly: true,
  sameSite: "lax",
  maxAge: 14 * 86_400,
} as const;

// Guests get a cart cookie on first use; signed-in users always use their account cart.
export function cartOwner(
  context: { locals: App.Locals; cookies: AstroCookies },
  create: boolean = true,
): CartOwner {
  if (context.locals.user)
    return { userId: context.locals.user.id, token: null };
  let token = context.locals.cartToken;
  if (!token && create) {
    token = newCartToken();
    context.cookies.set("cart", token, COOKIE);
    context.locals.cartToken = token;
  }
  return { userId: null, token };
}

// Domain errors become page messages; anything else is a bug and propagates to the 500 handler.
export function messageOf(error: unknown): string {
  if (error instanceof StoreError) return error.message;
  throw error;
}

export function statusOf(error: unknown): number {
  return error instanceof StoreError ? error.status : 500;
}

export function withMessage(path: string, message: string): string {
  return `${path}${path.includes("?") ? "&" : "?"}msg=${encodeURIComponent(message)}`;
}
