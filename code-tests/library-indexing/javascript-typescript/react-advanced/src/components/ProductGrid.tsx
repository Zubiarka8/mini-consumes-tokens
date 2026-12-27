import { memo } from 'react';
import { Link } from 'react-router';
import type { Product } from '../api/products.ts';
import { formatPrice } from './format.ts';

function ProductCard({ product }: { product: Product }) {
  return (
    <li>
      <Link to={`/products/${product.id}`}>{product.name}</Link> {formatPrice(product.priceCents)}
    </li>
  );
}

export const ProductGrid = memo(function ProductGrid({ products }: { products: Product[] }) {
  return (
    <ul>
      {products.map((product) => (
        <ProductCard key={product.id} product={product} />
      ))}
    </ul>
  );
});
