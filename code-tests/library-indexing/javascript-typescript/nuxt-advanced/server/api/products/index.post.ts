export default defineEventHandler(async (event) => {
  requireAdmin(event);
  const input = await readValidatedBody(event, validateProduct);
  setResponseStatus(event, 201);
  return insertProduct(input);
});
