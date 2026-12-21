import { randomBytes } from "node:crypto";
import { cookies } from "next/headers";
import { forbidden, redirect } from "next/navigation";
import { userForToken, type Role, type User } from "./auth.ts";
import { cartForToken, cartForUser } from "./cart.ts";
import { getDb } from "./db.ts";

export const SESSION_COOKIE = "session";
export const GUEST_CART_COOKIE = "guest_cart";
// shortcut: no `secure` flag because the example is served over plain http on
// localhost; set it behind HTTPS.
export const COOKIE_OPTIONS = {
  httpOnly: true,
  sameSite: "lax" as const,
  path: "/",
};

export async function currentUser(): Promise<User | null> {
  const token = (await cookies()).get(SESSION_COOKIE)?.value;
  return (token && userForToken(getDb(), token)) || null;
}

export async function requireUser(next: string): Promise<User> {
  const user = await currentUser();
  if (!user) redirect(`/login?next=${encodeURIComponent(next)}`);
  return user;
}

export async function requireRole(roles: Role[], next: string): Promise<User> {
  const user = await requireUser(next);
  if (!roles.includes(user.role)) forbidden();
  return user;
}

export async function currentCartId(
  create: boolean = false,
): Promise<number | null> {
  const user = await currentUser();
  if (user) return cartForUser(getDb(), user.id);
  const store = await cookies();
  let token = store.get(GUEST_CART_COOKIE)?.value;
  if (!token) {
    if (!create) return null;
    token = randomBytes(24).toString("hex");
    store.set(GUEST_CART_COOKIE, token, COOKIE_OPTIONS);
  }
  return cartForToken(getDb(), token, create);
}

export type SearchParams = Promise<
  Record<string, string | string[] | undefined>
>;

export function param(
  params: Record<string, string | string[] | undefined>,
  key: string,
): string {
  const value = params[key];
  return (Array.isArray(value) ? value[0] : value) ?? "";
}
