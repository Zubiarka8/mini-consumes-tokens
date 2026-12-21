export default storeHandler(async (event) => {
  const body = (await readBody(event)) ?? {};
  return joinPlan(
    useDb(),
    requireUser(event),
    String(body.plan ?? ""),
    String(body.card ?? ""),
  );
});
