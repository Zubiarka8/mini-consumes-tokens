export default defineNuxtPlugin(() => {
  const session = useCookie('admin_session');
  const api = $fetch.create({
    onRequest({ options }) {
      if (session.value) options.headers.set('authorization', `Bearer ${session.value}`);
    },
  });
  return { provide: { api } };
});
