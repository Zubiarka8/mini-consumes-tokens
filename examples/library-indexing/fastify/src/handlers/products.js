export async function listProducts(request) {
  return this.catalog.list(request.query.q ?? '');
}

export async function showProduct(request, reply) {
  const product = this.catalog.find(request.params.id);
  if (!product) return reply.code(404).send({ error: 'product not found' });
  return product;
}

export async function createProduct(request, reply) {
  reply.code(201);
  return this.catalog.add(request.body);
}
