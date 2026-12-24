import { fetchJson } from './client.ts';

export interface Product {
  id: string;
  name: string;
  priceCents: number;
}

export interface Review {
  author: string;
  rating: number;
  text: string;
}

export function getProducts(query: string, signal?: AbortSignal): Promise<Product[]> {
  return fetchJson<Product[]>(`/api/products?q=${encodeURIComponent(query)}`, { signal });
}

export function getProduct(id: string, signal?: AbortSignal): Promise<Product> {
  return fetchJson<Product>(`/api/products/${id}`, { signal });
}

export function getReviews(id: string): Promise<Review[]> {
  return fetchJson<Review[]>(`/api/products/${id}/reviews`);
}
