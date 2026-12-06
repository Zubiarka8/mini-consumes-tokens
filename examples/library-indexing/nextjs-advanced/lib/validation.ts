export interface ProductInput {
  name: string;
  slug: string;
  priceCents: number;
}

export type FieldErrors = Partial<Record<keyof ProductInput, string>>;

export function slugify(name: string): string {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}

export function parseProduct(fields: { name?: unknown; price?: unknown }):
  | { ok: true; value: ProductInput }
  | { ok: false; errors: FieldErrors } {
  const errors: FieldErrors = {};
  const name = typeof fields.name === 'string' ? fields.name.trim() : '';
  const price = Number(fields.price);
  if (name.length < 2) errors.name = 'Name needs at least 2 characters.';
  if (!Number.isInteger(price) || price < 0) errors.priceCents = 'Price must be a whole number of cents.';
  if (Object.keys(errors).length > 0) return { ok: false, errors };
  return { ok: true, value: { name, slug: slugify(name), priceCents: price } };
}
