import { lazy, Suspense } from 'react';
import { useFetcher, useLoaderData, type ActionFunctionArgs, type LoaderFunctionArgs } from 'react-router';
import { getProduct, getReviews } from '../api/products.ts';
import { ErrorBoundary } from '../components/ErrorBoundary.tsx';
import { formatPrice } from '../components/format.ts';
import { useCart } from '../state/cart-context.tsx';

const Reviews = lazy(() => import('../components/Reviews.tsx'));

export async function productLoader({ params, request }: LoaderFunctionArgs) {
  const product = await getProduct(params.id!, request.signal);
  // Not awaited: the page streams reviews in behind Suspense.
  return { product, reviews: getReviews(product.id) };
}

export async function addToCartAction({ request }: ActionFunctionArgs) {
  const form = await request.formData();
  return { added: String(form.get('productId')) };
}

export function ProductPage() {
  const { product, reviews } = useLoaderData<typeof productLoader>();
  const fetcher = useFetcher<typeof addToCartAction>();
  const { dispatch } = useCart();
  return (
    <article>
      <h1>{product.name}</h1>
      <p>{formatPrice(product.priceCents)}</p>
      <fetcher.Form method="post" onSubmit={() => dispatch({ type: 'added', product })}>
        <input type="hidden" name="productId" value={product.id} />
        <button>Add to cart</button>
      </fetcher.Form>
      <ErrorBoundary fallback={<p>Reviews are unavailable.</p>}>
        <Suspense fallback={<p>Loading reviews…</p>}>
          <Reviews reviews={reviews} />
        </Suspense>
      </ErrorBoundary>
    </article>
  );
}
