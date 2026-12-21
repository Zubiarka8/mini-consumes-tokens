export default storeHandler((event) => {
  const query = getQuery(event);
  const db = useDb();
  const user = currentUser(event);
  const result = listProducts(db, {
    q: String(query.q ?? ""),
    category: String(query.category ?? ""),
    inStock: query.in_stock === "1",
    sort: String(query.sort ?? "name") as "name",
    page: Number(query.page ?? 1),
  });
  return {
    ...result,
    categories: listCategories(db),
    favorites: user ? favoriteIds(db, user.id) : [],
  };
});
