export default storeHandler((event) =>
  orderForViewer(useDb(), requireUser(event), idParam(event)),
);
