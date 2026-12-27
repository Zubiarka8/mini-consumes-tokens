import { listProducts } from '#lib/server/db.js';

/** @type {import('./$types').RequestHandler} */
export async function GET() {
  return Response.json(await listProducts());
}
