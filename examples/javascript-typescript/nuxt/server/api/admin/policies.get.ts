export default storeHandler((event) => {
  requireUser(event, ["manager"]);
  return listPolicies(useDb());
});
