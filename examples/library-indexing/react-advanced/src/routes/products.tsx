import { Form, useLoaderData, type LoaderFunctionArgs } from 'react-router';
import { getProducts } from '../api/products.ts';
import { ProductGrid } from '../components/ProductGrid.tsx';
import { SearchInput } from '../components/SearchInput.tsx';

export async function productsLoader({ request }: LoaderFunctionArgs) {
  const query = new URL(request.url).searchParams.get('q') ?? '';
  return { query, products: await getProducts(query, request.signal) };
}

export function ProductsPage() {
  const { query, products } = useLoaderData<typeof productsLoader>();
  return (
    <>
      <Form role="search">
        <SearchInput defaultValue={query} />
      </Form>
      <ProductGrid products={products} />
    </>
  );
}
