export default storeHandler((event) => {
  setDefaultAddress(useDb(), requireUser(event).id, idParam(event));
  return { ok: true };
});
