import { notFound } from 'next/navigation';
import { findProduct, listProducts } from '../../../lib/products';

export function generateStaticParams() { return listProducts().map(product => ({ id: product.id })); }
export default async function ProductPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  const product = findProduct(id);
  if (!product) notFound();
  return <main><h1>{product.name}</h1><p>{product.description}</p><p>{product.price}</p></main>;
}
