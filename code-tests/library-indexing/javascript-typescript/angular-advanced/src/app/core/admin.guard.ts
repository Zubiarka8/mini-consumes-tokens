import { inject } from '@angular/core';
import { Router, type CanActivateFn } from '@angular/router';
import { AuthService } from './auth.service.ts';

export const adminGuard: CanActivateFn = () => {
  return inject(AuthService).isAdmin() || inject(Router).createUrlTree(['/']);
};
