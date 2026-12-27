import fp from 'fastify-plugin';
import { ProductRepository } from '../domain/product-repository.ts';

declare module 'fastify' {
  interface FastifyInstance {
    products: ProductRepository;
  }
}

// fastify-plugin skips encapsulation, so the decorator is visible to every route plugin.
export default fp(async function repository(fastify) {
  fastify.decorate('products', new ProductRepository());
}, { name: 'repository' });
