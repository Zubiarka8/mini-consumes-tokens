export default storeHandler(async (event) => {
  const user = requireUser(event, ["manager"]);
  const approve = (await readBody(event))?.approve;
  // A malformed decision must not fall through to "reject".
  if (typeof approve !== "boolean")
    throw new StoreError("Send approve: true or false", 400, "approve");
  return decideReturn(useDb(), user, idParam(event), approve);
});
