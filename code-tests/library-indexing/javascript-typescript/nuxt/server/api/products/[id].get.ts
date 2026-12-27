export default defineEventHandler((event) => {
  const product = findProduct(getRouterParam(event, 'id') ?? '');
  if (!product) {
    throw createError({ status: 404, statusText: 'Product not found' });
  }
  return product;
});
