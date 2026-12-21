export default storeHandler(async (event) => {
  const body = (await readBody(event)) ?? {};
  return requestReturn(
    useDb(),
    requireUser(event),
    idParam(event),
    body.items,
    body.reason,
  );
});
