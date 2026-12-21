export default storeHandler(async (event) => {
  requireUser(event, ["manager"]);
  const body = (await readBody(event)) ?? {};
  return createPolicy(useDb(), body, body.activate === true);
});
