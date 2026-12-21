export default storeHandler(async (event) => {
  const user = requireUser(event, ["support", "manager"]);
  return advanceShipment(
    useDb(),
    user,
    idParam(event),
    (await readBody(event))?.status,
  );
});
