import { useMemo, useState } from 'react';
import { filterProducts, listProducts } from '../services/productsApi';

export function useProducts() {
  const [products] = useState(listProducts);
  const [query, setQuery] = useState('');
  const filtered = useMemo(() => filterProducts(products, query), [products, query]);
  return { products: filtered, query, setQuery };
}
