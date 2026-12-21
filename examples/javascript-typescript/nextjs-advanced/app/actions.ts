'use server';

import { revalidatePath } from 'next/cache';
import { redirect } from 'next/navigation';
import { insertProduct } from '../lib/db.ts';
import { isAdmin } from '../lib/session.ts';
import { parseProduct, type FieldErrors } from '../lib/validation.ts';

export interface CreateProductState {
  errors: FieldErrors;
}

export async function createProduct(_previous: CreateProductState, formData: FormData): Promise<CreateProductState> {
  // Server Actions are public endpoints: check authorization inside the action.
  if (!(await isAdmin())) return { errors: { name: 'Not allowed.' } };
  const parsed = parseProduct({ name: formData.get('name'), price: formData.get('price') });
  if (!parsed.ok) return { errors: parsed.errors };
  const product = await insertProduct(parsed.value);
  revalidatePath('/');
  redirect(`/products/${product.slug}`);
}
