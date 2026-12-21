export default storeHandler((event) => {
  const db = useDb();
  const lines = cartLines(db, cartIdFor(event));
  return { lines, quote: quote(db, currentUser(event), lines) };
});
