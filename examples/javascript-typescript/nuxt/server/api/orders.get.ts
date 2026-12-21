export default storeHandler((event) =>
  listOrders(useDb(), requireUser(event).id),
);
