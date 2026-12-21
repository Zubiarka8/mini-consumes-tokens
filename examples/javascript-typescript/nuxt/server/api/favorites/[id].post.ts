export default storeHandler((event) => {
  addFavorite(useDb(), requireUser(event).id, idParam(event));
  return { favorite: true };
});
