import type { Routes } from "@angular/router";
import { authGuard } from "./core/guards";
import { CatalogComponent } from "./pages/catalog.component";

export const routes: Routes = [
  {
    path: "",
    pathMatch: "full",
    component: CatalogComponent,
    title: "Catalog",
  },
  {
    path: "products/:slug",
    loadComponent: () =>
      import("./pages/product.component").then((m) => m.ProductComponent),
  },
  {
    path: "cart",
    loadComponent: () =>
      import("./pages/cart.component").then((m) => m.CartComponent),
  },
  {
    path: "login",
    loadComponent: () =>
      import("./pages/login.component").then((m) => m.LoginComponent),
  },
  {
    path: "register",
    loadComponent: () =>
      import("./pages/register.component").then((m) => m.RegisterComponent),
  },
  {
    path: "membership",
    loadComponent: () =>
      import("./pages/membership.component").then((m) => m.MembershipComponent),
  },
  {
    path: "favorites",
    canActivate: [authGuard],
    loadComponent: () =>
      import("./pages/favorites.component").then((m) => m.FavoritesComponent),
  },
  {
    path: "account",
    canActivate: [authGuard],
    loadComponent: () =>
      import("./pages/account.component").then((m) => m.AccountComponent),
  },
  {
    path: "checkout",
    canActivate: [authGuard],
    loadComponent: () =>
      import("./pages/checkout.component").then((m) => m.CheckoutComponent),
  },
  {
    path: "orders",
    canActivate: [authGuard],
    loadComponent: () =>
      import("./pages/orders.component").then((m) => m.OrdersComponent),
  },
  {
    path: "orders/:id",
    canActivate: [authGuard],
    loadComponent: () =>
      import("./pages/order-detail.component").then(
        (m) => m.OrderDetailComponent,
      ),
  },
  {
    path: "admin",
    canActivate: [authGuard],
    data: { roles: ["support", "manager"] },
    loadComponent: () =>
      import("./pages/admin.component").then((m) => m.AdminComponent),
  },
  {
    path: "demo/products",
    loadComponent: () =>
      import("./products/products.component").then((m) => m.ProductsComponent),
  },
  {
    path: "forbidden",
    loadComponent: () =>
      import("./pages/forbidden.component").then((m) => m.ForbiddenComponent),
  },
  {
    path: "**",
    loadComponent: () =>
      import("./pages/not-found.component").then((m) => m.NotFoundComponent),
  },
];
