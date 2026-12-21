export default storeHandler((event) =>
  listFavorites(useDb(), requireUser(event).id),
);
