import Link from 'next/link';
import type { Product } from '../lib/products';
export default function ProductCard({ product }: { product: Product }) {
  return <article><h2><Link href={`/products/${product.id}`}>{product.name}</Link></h2><p>{product.price}</p></article>;
}
