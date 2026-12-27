import type { Routes } from '@angular/router';
import { adminGuard } from './core/admin.guard.ts';

export const routes: Routes = [
  { path: '', pathMatch: 'full', redirectTo: 'products' },
  { path: 'products', loadChildren: () => import('./products/products.routes.ts').then((m) => m.PRODUCT_ROUTES) },
  {
    path: 'admin',
    canActivate: [adminGuard],
    loadComponent: () => import('./admin/admin.component.ts').then((m) => m.AdminComponent),
  },
];
