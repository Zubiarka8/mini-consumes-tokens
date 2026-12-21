export default storeHandler((event) => {
  const token = getCookie(event, "sid");
  if (token) logout(useDb(), token);
  deleteCookie(event, "sid");
  return { ok: true };
});
