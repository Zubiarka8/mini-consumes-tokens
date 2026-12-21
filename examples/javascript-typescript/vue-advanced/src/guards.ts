import type { RouteLocationNormalized } from 'vue-router';

export function isAdmin(): boolean {
  return document.cookie.split('; ').includes('role=admin');
}

export function requireAdmin(to: RouteLocationNormalized) {
  if (to.meta.requiresAdmin && !isAdmin()) return { path: '/', query: { denied: to.fullPath } };
  return true;
}
