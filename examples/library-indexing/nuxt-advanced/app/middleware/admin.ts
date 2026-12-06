export default defineNuxtRouteMiddleware(() => {
  const session = useCookie('admin_session');
  if (!session.value) return navigateTo('/');
});
