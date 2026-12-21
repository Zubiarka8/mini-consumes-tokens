export default storeHandler((event) =>
  cancelOrder(useDb(), requireUser(event), idParam(event)),
);
