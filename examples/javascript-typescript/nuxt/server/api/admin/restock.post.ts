export default storeHandler(async (event) => {
  requireUser(event, ["manager"]);
  const body = (await readBody(event)) ?? {};
  return { stock: restock(useDb(), body.productId, body.quantity) };
});
