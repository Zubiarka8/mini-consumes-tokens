import { ForbiddenError } from "./errors.ts";
import type { User } from "./types.ts";

export type Action =
  | "orders:view-any"
  | "shipments:advance"
  | "catalog:manage"
  | "returns:decide"
  | "admin:open";

const GRANTS: Record<User["role"], Action[]> = {
  customer: [],
  support: ["orders:view-any", "shipments:advance", "admin:open"],
  manager: [
    "orders:view-any",
    "shipments:advance",
    "catalog:manage",
    "returns:decide",
    "admin:open",
  ],
};

export function can(user: User | null, action: Action): boolean {
  return user !== null && GRANTS[user.role].includes(action);
}

export function requirePermission(
  user: User | null,
  action: Action,
): asserts user is User {
  if (!can(user, action))
    throw new ForbiddenError("You do not have access to this page.");
}

export function assertOrderAccess(user: User, order: { userId: number }): void {
  if (order.userId !== user.id && !can(user, "orders:view-any"))
    throw new ForbiddenError("This order belongs to another customer.");
}
