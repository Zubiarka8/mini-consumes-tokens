export default storeHandler(async (event) => {
  requireUser(event, ["manager"]);
  const active = (await readBody(event))?.active;
  if (typeof active !== "boolean")
    throw new StoreError("Send active: true or false", 400, "active");
  setCouponActive(useDb(), getRouterParam(event, "code") ?? "", active);
  return { ok: true };
});
