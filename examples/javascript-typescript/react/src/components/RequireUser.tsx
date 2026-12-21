import { Navigate, Outlet, useLocation } from "react-router";
import { useSession } from "../hooks/useSession";
import type { Role } from "../types";
import { Forbidden, Loading } from "./Status";

/** Anonymous visitors go to login and come back; a signed-in user without the role sees 403. */
export function RequireUser({ roles = [] }: { roles?: Role[] }) {
  const { user, ready } = useSession();
  const location = useLocation();
  if (!ready) return <Loading />;
  if (!user)
    return (
      <Navigate
        to={`/login?next=${encodeURIComponent(location.pathname + location.search)}`}
        replace
      />
    );
  if (roles.length && !roles.includes(user.role)) return <Forbidden />;
  return <Outlet />;
}
