import type { FastifyPluginAsync } from 'fastify';
import { newProductSchema } from '../../../schemas/product.ts';
import type { NewProduct } from '../../../domain/types.ts';

const products: FastifyPluginAsync = async (fastify) => {
  fastify.get('/', {
    schema: { response: { 200: { type: 'array', items: { $ref: 'product#' } } } },
  }, async () => fastify.products.all());

  fastify.get<{ Params: { id: string } }>('/:id', {
    schema: { response: { 200: { $ref: 'product#' } } },
  }, async (request, reply) => {
    const product = fastify.products.byId(request.params.id);
    if (!product) return reply.callNotFound();
    return product;
  });

  fastify.post<{ Body: NewProduct }>('/', {
    schema: { body: newProductSchema, response: { 201: { $ref: 'product#' } } },
  }, async (request, reply) => {
    reply.code(201);
    return fastify.products.insert(request.body);
  });
};

export default products;
