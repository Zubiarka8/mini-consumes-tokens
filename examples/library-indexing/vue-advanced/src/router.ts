import { createRouter, createWebHistory } from 'vue-router';
import { requireAdmin } from './guards.ts';

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'catalog', component: () => import('./views/CatalogView.vue') },
    { path: '/products/:id', name: 'product', component: () => import('./views/ProductView.vue'), props: true },
    { path: '/admin', name: 'admin', component: () => import('./views/AdminView.vue'), meta: { requiresAdmin: true } },
  ],
});

router.beforeEach(requireAdmin);
