export default defineEventHandler((event) => {
  const product = findProduct(getRouterParam(event, 'id') ?? '');
  if (!product) throw createError({ statusCode: 404, statusMessage: 'Product not found' });
  return product;
});
