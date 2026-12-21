export function createReviewService() {
  const reviews = [];
  return {
    forProduct(productId) {
      return reviews.filter((review) => review.productId === productId);
    },
    add(productId, { rating, text }) {
      const review = { productId, rating, text };
      reviews.push(review);
      return review;
    },
  };
}
