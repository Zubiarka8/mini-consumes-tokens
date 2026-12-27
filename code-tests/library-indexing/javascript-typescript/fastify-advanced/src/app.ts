import { fileURLToPath } from 'node:url';
import AutoLoad from '@fastify/autoload';
import type { FastifyInstance } from 'fastify';

export const options = { adminToken: process.env.ADMIN_TOKEN ?? 'change-me' };

export default async function serviceApp(fastify: FastifyInstance, opts: typeof options) {
  await fastify.register(AutoLoad, {
    dir: fileURLToPath(new URL('./plugins', import.meta.url)),
    options: opts,
  });
  fastify.register(AutoLoad, {
    dir: fileURLToPath(new URL('./routes', import.meta.url)),
    autoHooks: true,
    cascadeHooks: true,
    options: opts,
  });

  fastify.setErrorHandler((error, request, reply) => {
    request.log.error({ err: error }, 'request failed');
    const status = error.statusCode ?? 500;
    reply.code(status).send({ error: status < 500 ? error.message : 'internal error' });
  });

  fastify.setNotFoundHandler((request, reply) => {
    reply.code(404).send({ error: `${request.method} ${request.url} not found` });
  });
}
