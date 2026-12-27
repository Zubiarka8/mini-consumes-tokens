import fp from 'fastify-plugin';
import { productSchema } from '../schemas/product.ts';

// Shared schemas are added once at the root so every route can `$ref` them.
export default fp(async function schemas(fastify) {
  fastify.addSchema(productSchema);
}, { name: 'schemas' });
