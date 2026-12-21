export default storeHandler((event) => {
  removeFavorite(useDb(), requireUser(event).id, idParam(event));
  return { favorite: false };
});
