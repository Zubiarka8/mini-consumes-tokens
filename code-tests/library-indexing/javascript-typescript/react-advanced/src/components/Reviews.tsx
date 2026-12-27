import { use } from 'react';
import type { Review } from '../api/products.ts';

export default function Reviews({ reviews }: { reviews: Promise<Review[]> }) {
  const list = use(reviews);
  return (
    <ul>
      {list.map((review) => (
        <li key={review.author}>
          {review.rating}/5 {review.text}
        </li>
      ))}
    </ul>
  );
}
