import { defineCollection, reference } from 'astro:content';
import { file, glob } from 'astro/loaders';
import { z } from 'astro/zod';

const categories = defineCollection({
  loader: file('src/data/categories.json'),
  schema: z.object({ title: z.string() }),
});

const products = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/data/products' }),
  schema: z.object({
    name: z.string(),
    priceCents: z.number().int().nonnegative(),
    discountPercent: z.number().min(0).max(90).default(0),
    category: reference('categories'),
  }),
});

export const collections = { categories, products };
