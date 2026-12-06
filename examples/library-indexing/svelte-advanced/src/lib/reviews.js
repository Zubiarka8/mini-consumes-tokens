/** @typedef {{ author: string; rating: number; text: string }} Review */

/**
 * @param {FormData} data
 * @returns {{ ok: true; review: Review } | { ok: false; message: string; values: Record<string, string> }}
 */
export function parseReview(data) {
  const author = String(data.get('author') ?? '').trim();
  const text = String(data.get('text') ?? '').trim();
  const rating = Number(data.get('rating'));
  const values = { author, text, rating: String(data.get('rating') ?? '') };
  if (!author) return { ok: false, message: 'Name is required.', values };
  if (!Number.isInteger(rating) || rating < 1 || rating > 5) return { ok: false, message: 'Rating must be 1 to 5.', values };
  return { ok: true, review: { author, rating, text } };
}

/** @param {Review[]} reviews */
export function averageRating(reviews) {
  if (reviews.length === 0) return 0;
  return Math.round((reviews.reduce((sum, r) => sum + r.rating, 0) / reviews.length) * 10) / 10;
}
