export default storeHandler((event) => {
  const user = requireUser(event);
  const db = useDb();
  return {
    user,
    addresses: listAddresses(db, user.id),
    plan: planFor(db, user),
    plans: listPlans(db),
  };
});
