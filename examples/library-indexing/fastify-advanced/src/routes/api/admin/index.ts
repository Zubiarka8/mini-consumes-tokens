import type { FastifyPluginAsync } from 'fastify';

// The hook is encapsulated: it only runs for routes registered in this plugin.
const admin: FastifyPluginAsync = async (fastify) => {
  fastify.addHook('onRequest', fastify.authenticate);

  fastify.delete<{ Params: { id: string } }>('/products/:id', async (request, reply) => {
    if (!fastify.products.remove(request.params.id)) return reply.callNotFound();
    return reply.code(204).send();
  });
};

export default admin;
