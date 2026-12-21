export default storeHandler(async (event) =>
  updateProfile(useDb(), requireUser(event), (await readBody(event))?.name),
);
