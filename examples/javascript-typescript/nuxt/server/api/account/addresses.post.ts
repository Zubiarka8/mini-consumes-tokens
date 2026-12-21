export default storeHandler(async (event) => {
  const user = requireUser(event);
  const body = (await readBody(event)) ?? {};
  return addAddress(useDb(), user.id, body, Boolean(body.is_default));
});
