import { error, fail, redirect } from '@sveltejs/kit';
import { addReview, findProduct } from '#lib/server/db.js';
import { averageRating, parseReview } from '#lib/reviews.js';

/** @type {import('./$types').PageServerLoad} */
export async function load({ params }) {
  const product = await findProduct(params.id);
  if (!product) error(404, 'Product not found');
  return { product, average: averageRating(product.reviews) };
}

/** @satisfies {import('./$types').Actions} */
export const actions = {
  review: async ({ request, params, locals }) => {
    if (!locals.user) redirect(303, '/login');
    const parsed = parseReview(await request.formData());
    if (!parsed.ok) return fail(400, { message: parsed.message, values: parsed.values });
    await addReview(params.id, parsed.review);
    return { success: true };
  },
};
