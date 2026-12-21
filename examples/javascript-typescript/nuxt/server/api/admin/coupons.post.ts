export default storeHandler(async (event) => {
  requireUser(event, ["manager"]);
  return saveCoupon(useDb(), (await readBody(event)) ?? {});
});
