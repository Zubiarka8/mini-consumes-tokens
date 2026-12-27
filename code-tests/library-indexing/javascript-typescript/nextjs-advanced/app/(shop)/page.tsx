import Link from 'next/link';
import { listProducts } from '../../lib/db.ts';
import { PriceTag } from '../../components/PriceTag.tsx';

export default async function HomePage() {
  const products = await listProducts();
  return (
    <ul>
      {products.map((product) => (
        <li key={product.slug}>
          <Link href={`/products/${product.slug}`}>{product.name}</Link> <PriceTag cents={product.priceCents} />
        </li>
      ))}
    </ul>
  );
}
