import { inject } from "@angular/core";
import { type CanActivateFn, Router } from "@angular/router";
import { SessionService } from "./session.service";

// Anonymous visitors to protected pages go to login; signed-in users without the role see 403.
export const authGuard: CanActivateFn = async (route, state) => {
  const session = inject(SessionService);
  const router = inject(Router);
  await session.load();
  const user = session.user();
  if (!user)
    return router.createUrlTree(["/login"], {
      queryParams: { next: state.url },
    });
  const roles = route.data["roles"] as string[] | undefined;
  return roles && !roles.includes(user.role)
    ? router.createUrlTree(["/forbidden"])
    : true;
};
