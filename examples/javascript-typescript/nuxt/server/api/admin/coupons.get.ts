export default storeHandler((event) => {
  requireUser(event, ["manager"]);
  return listCoupons(useDb());
});
