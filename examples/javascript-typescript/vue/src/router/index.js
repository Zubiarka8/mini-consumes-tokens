import { createRouter, createWebHistory } from "vue-router";
import { useSessionStore } from "../stores/session.js";
import CatalogView from "../views/CatalogView.vue";

const routes = [
  { path: "/", name: "catalog", component: CatalogView },
  {
    path: "/products/:slug",
    name: "product",
    component: () => import("../views/ProductView.vue"),
    props: true,
  },
  {
    path: "/cart",
    name: "cart",
    component: () => import("../views/CartView.vue"),
  },
  {
    path: "/login",
    name: "login",
    component: () => import("../views/LoginView.vue"),
  },
  {
    path: "/register",
    name: "register",
    component: () => import("../views/RegisterView.vue"),
  },
  {
    path: "/membership",
    name: "membership",
    component: () => import("../views/MembershipView.vue"),
  },
  {
    path: "/favorites",
    name: "favorites",
    component: () => import("../views/FavoritesView.vue"),
    meta: { requiresAuth: true },
  },
  {
    path: "/account",
    name: "account",
    component: () => import("../views/AccountView.vue"),
    meta: { requiresAuth: true },
  },
  {
    path: "/checkout",
    name: "checkout",
    component: () => import("../views/CheckoutView.vue"),
    meta: { requiresAuth: true },
  },
  {
    path: "/orders",
    name: "orders",
    component: () => import("../views/OrdersView.vue"),
    meta: { requiresAuth: true },
  },
  {
    path: "/orders/:id",
    name: "order",
    component: () => import("../views/OrderDetailView.vue"),
    props: true,
    meta: { requiresAuth: true },
  },
  {
    path: "/admin",
    name: "admin",
    component: () => import("../views/AdminView.vue"),
    meta: { requiresAuth: true, roles: ["support", "manager"] },
  },
  {
    path: "/forbidden",
    name: "forbidden",
    component: () => import("../views/ForbiddenView.vue"),
  },
  {
    path: "/:pathMatch(.*)*",
    name: "not-found",
    component: () => import("../views/NotFoundView.vue"),
  },
];

const router = createRouter({
  history: createWebHistory(),
  routes,
  scrollBehavior: () => ({ top: 0 }),
});

// Anonymous visitors to protected pages go to login; signed-in users without the role see 403.
router.beforeEach(async (to) => {
  const session = useSessionStore();
  await session.load();
  if (to.meta.requiresAuth && !session.user)
    return { name: "login", query: { next: to.fullPath } };
  if (to.meta.roles && !to.meta.roles.includes(session.user.role))
    return { name: "forbidden" };
  return true;
});

export default router;
