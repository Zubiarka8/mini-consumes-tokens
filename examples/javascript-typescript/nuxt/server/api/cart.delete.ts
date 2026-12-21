export default storeHandler((event) => {
  const cartId = cartIdFor(event);
  if (cartId) emptyCart(useDb(), cartId);
  return { ok: true };
});
