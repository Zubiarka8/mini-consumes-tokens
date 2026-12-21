// Pages opt in with definePageMeta({ middleware: 'auth', roles: [...] }).
export default defineNuxtRouteMiddleware((to) => {
  const { user } = useSession();
  if (!user.value)
    return navigateTo({ path: "/login", query: { next: to.fullPath } });
  const roles = to.meta.roles as string[] | undefined;
  if (roles && !roles.includes(user.value.role)) {
    throw createError({
      status: 403,
      statusText: "Forbidden",
      message: "Your account cannot open this page",
      fatal: true,
    });
  }
});
