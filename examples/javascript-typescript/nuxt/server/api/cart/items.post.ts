import { quantityError, wholeNumber } from "#shared/validation";

// Body: { productId, quantity, mode: 'add' | 'set' }; quantity 0 with mode 'set' removes the line.
export default storeHandler(async (event) => {
  const body = (await readBody(event)) ?? {};
  const mode = body.mode ?? "add";
  // A missing quantity means one; an explicit null or "" is malformed.
  const raw = body.quantity === undefined ? 1 : body.quantity;
  // Malformed quantities ("", null, -1, 1.5) are rejected before they can remove or lower a line.
  const invalid =
    mode === "add" || mode === "set"
      ? quantityError(raw, { min: mode === "set" ? 0 : 1 })
      : 'Send mode "add" or "set".';
  if (invalid)
    throw new StoreError(
      invalid,
      400,
      mode === "add" || mode === "set" ? "quantity" : "mode",
    );
  const productId = wholeNumber(body.productId);
  if (!(productId > 0)) throw new NotFoundError("Product");
  const db = useDb();
  const cartId = cartIdFor(event, true) as number;
  const user = currentUser(event);
  const quantity = wholeNumber(raw);
  const saved =
    mode === "set"
      ? setCartItem(db, cartId, productId, quantity, user)
      : addToCart(db, cartId, productId, quantity, user);
  return {
    quantity: saved,
    count: cartLines(db, cartId).reduce((sum, line) => sum + line.quantity, 0),
  };
});
