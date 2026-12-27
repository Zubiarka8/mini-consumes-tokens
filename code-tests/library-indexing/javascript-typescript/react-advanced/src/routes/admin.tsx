import { useLoaderData } from 'react-router';
import { getProducts } from '../api/products.ts';

// Loaded through the route's `lazy`: React Router reads these named exports.
export async function loader() {
  return { count: (await getProducts('')).length };
}

export function Component() {
  const { count } = useLoaderData<typeof loader>();
  return <h1>{count} products</h1>;
}
