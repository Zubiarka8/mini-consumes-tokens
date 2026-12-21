export default storeHandler((event) => {
  requireUser(event, ["manager"]);
  activatePolicy(useDb(), idParam(event));
  return { ok: true };
});
