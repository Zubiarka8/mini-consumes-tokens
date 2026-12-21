export default defineNuxtPlugin(async () => {
  const { loaded, refresh } = useSession();
  if (!loaded.value) await refresh();
});
