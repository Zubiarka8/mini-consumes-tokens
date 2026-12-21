export default storeHandler(async (event) => {
  const body = await readBody(event);
  const db = useDb();
  registerUser(db, body ?? {});
  const { user, token } = login(db, body.email, body.password);
  setCookie(event, "sid", token, {
    httpOnly: true,
    sameSite: "lax",
    path: "/",
  });
  mergeGuestCart(db, getCookie(event, "cart"), user.id);
  deleteCookie(event, "cart");
  return user;
});
