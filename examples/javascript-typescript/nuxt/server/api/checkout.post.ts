export default storeHandler(async (event) => {
  const body = (await readBody(event)) ?? {};
  return checkout(useDb(), requireUser(event), {
    idempotencyKey: body.idempotencyKey,
    card: body.card,
    coupon: body.coupon,
    addressId: Number(body.addressId) || undefined,
  });
});
