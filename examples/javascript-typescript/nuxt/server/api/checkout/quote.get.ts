export default storeHandler((event) => {
  const user = requireUser(event);
  const db = useDb();
  const lines = cartLines(db, cartIdFor(event));
  return {
    lines,
    addresses: listAddresses(db, user.id),
    quote: quote(db, user, lines, String(getQuery(event).coupon ?? "")),
  };
});
