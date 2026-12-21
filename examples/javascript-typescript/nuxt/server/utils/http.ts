import type { H3Event } from "h3";
import { StoreError } from "../lib/errors.ts";
import type { Role, User } from "../lib/accounts.ts";

// Turns domain errors into HTTP errors with their user-facing message.
export function storeHandler<T>(handler: (event: H3Event) => T | Promise<T>) {
  return defineEventHandler(async (event) => {
    try {
      return await handler(event);
    } catch (error) {
      if (error instanceof StoreError)
        throw createError({
          status: error.status,
          statusText: error.message,
          message: error.message,
          data: { field: error.field, fields: error.fields },
        });
      throw error;
    }
  });
}

export function currentUser(event: H3Event): User | null {
  return (event.context.user as User | null) ?? null;
}

export function requireUser(event: H3Event, roles: Role[] = []): User {
  return requireRole(currentUser(event), roles);
}

export function idParam(event: H3Event, name = "id"): number {
  const id = Number(getRouterParam(event, name));
  if (!Number.isInteger(id) || id <= 0) throw new StoreError("Invalid id", 404);
  return id;
}

// Signed-in users use their account cart; guests get a cart keyed by an httpOnly cookie.
export function cartIdFor(event: H3Event, create = false): number | null {
  const user = currentUser(event);
  if (user) return cartFor(useDb(), { userId: user.id }, create);
  let token = getCookie(event, "cart");
  if (!token && create) {
    token = crypto.randomUUID();
    setCookie(event, "cart", token, {
      httpOnly: true,
      sameSite: "lax",
      path: "/",
    });
  }
  return cartFor(useDb(), { guestToken: token }, create);
}
