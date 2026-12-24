import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import { findProduct, listProducts } from '../../../../lib/db.ts';
import { PriceTag } from '../../../../components/PriceTag.tsx';

type Props = { params: Promise<{ slug: string }> };

export async function generateStaticParams() {
  return (await listProducts()).map((product) => ({ slug: product.slug }));
}

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const product = await findProduct((await params).slug);
  return { title: product?.name ?? 'Not found' };
}

export default async function ProductPage({ params }: Props) {
  const product = await findProduct((await params).slug);
  if (!product) notFound();
  return (
    <article>
      <h1>{product.name}</h1>
      <PriceTag cents={product.priceCents} />
    </article>
  );
}
