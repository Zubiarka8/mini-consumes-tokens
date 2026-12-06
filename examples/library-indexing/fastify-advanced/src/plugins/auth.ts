import fp from 'fastify-plugin';
import type { FastifyReply, FastifyRequest } from 'fastify';
import { readBearer } from '../lib/bearer.ts';

declare module 'fastify' {
  interface FastifyInstance {
    authenticate(request: FastifyRequest, reply: FastifyReply): Promise<void>;
  }
  interface FastifyRequest {
    adminToken: string | null;
  }
}

export default fp(async function auth(fastify, opts: { adminToken: string }) {
  fastify.decorateRequest('adminToken', null);
  fastify.decorate('authenticate', async function authenticate(request: FastifyRequest, reply: FastifyReply) {
    request.adminToken = readBearer(request.headers.authorization);
    if (request.adminToken !== opts.adminToken) {
      await reply.code(401).send({ error: 'unauthorized' });
    }
  });
}, { name: 'auth', dependencies: ['repository'] });
