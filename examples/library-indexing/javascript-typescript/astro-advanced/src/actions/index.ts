import { ActionError, defineAction } from 'astro:actions';
import { z } from 'astro/zod';
import { saveReview } from '../lib/reviews.ts';

export const server = {
  addReview: defineAction({
    accept: 'form',
    input: z.object({ productId: z.string(), rating: z.coerce.number().int().min(1).max(5) }),
    handler: async ({ productId, rating }, context) => {
      if (!context.locals.user) throw new ActionError({ code: 'UNAUTHORIZED', message: 'Sign in to review.' });
      return saveReview(productId, { author: context.locals.user.name, rating });
    },
  }),
};
