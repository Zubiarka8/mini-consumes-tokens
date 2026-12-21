export default storeHandler((event) => {
  const db = useDb();
  const product = findProduct(db, getRouterParam(event, "id") ?? "");
  if (!product) throw new NotFoundError("Product");
  const user = currentUser(event);
  return {
    product,
    favorite: user ? favoriteIds(db, user.id).includes(product.id) : false,
  };
});
