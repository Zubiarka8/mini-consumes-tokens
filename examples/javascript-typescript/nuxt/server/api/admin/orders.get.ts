export default storeHandler((event) => {
  requireUser(event, ["support", "manager"]);
  const query = getQuery(event);
  const db = useDb();
  return {
    orders: listAdminOrders(db, {
      q: String(query.q ?? ""),
      status: String(query.status ?? ""),
    }),
    returns: listPendingReturns(db),
    stock: listStock(db),
  };
});
