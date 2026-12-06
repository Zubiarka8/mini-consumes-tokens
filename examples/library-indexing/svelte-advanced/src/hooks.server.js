import { sequence } from '@sveltejs/kit/hooks';
import { readUser } from '#lib/server/session.js';

/** @type {import('@sveltejs/kit/hooks').Handle} */
async function authenticate({ event, resolve }) {
  event.locals.user = readUser(event.cookies);
  return resolve(event);
}

/** @type {import('@sveltejs/kit/hooks').Handle} */
async function securityHeaders({ event, resolve }) {
  const response = await resolve(event);
  response.headers.set('x-content-type-options', 'nosniff');
  return response;
}

export const handle = sequence(authenticate, securityHeaders);

/** @type {import('@sveltejs/kit/hooks').HandleServerError} */
export function handleError({ error, status }) {
  if (status >= 500) console.error(error);
  return { status, message: status === 404 ? 'Not found' : 'Something went wrong' };
}
