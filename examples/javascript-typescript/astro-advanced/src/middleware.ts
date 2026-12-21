import { defineMiddleware, sequence } from 'astro:middleware';
import { readUser } from './lib/session.ts';

const authenticate = defineMiddleware((context, next) => {
  context.locals.user = readUser(context.cookies);
  return next();
});

const securityHeaders = defineMiddleware(async (_context, next) => {
  const response = await next();
  response.headers.set('x-content-type-options', 'nosniff');
  return response;
});

export const onRequest = sequence(authenticate, securityHeaders);
