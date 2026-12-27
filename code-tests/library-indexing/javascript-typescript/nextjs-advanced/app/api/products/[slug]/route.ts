import { findProduct } from '../../../../lib/db.ts';

export async function GET(_request: Request, { params }: { params: Promise<{ slug: string }> }) {
  const product = await findProduct((await params).slug);
  if (!product) return Response.json({ error: 'not found' }, { status: 404 });
  return Response.json(product);
}
