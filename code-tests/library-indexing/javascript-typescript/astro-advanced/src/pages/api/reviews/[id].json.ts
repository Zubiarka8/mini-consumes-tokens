import type { APIRoute } from 'astro';
import { listReviews } from '../../../lib/reviews.ts';

export const prerender = false;

export const GET = (({ params }) => Response.json(listReviews(params.id ?? ''))) satisfies APIRoute;
