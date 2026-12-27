export default defineEventHandler((event) => {
  const query = getQuery(event);
  return listProducts(String(query.q ?? ''));
});
