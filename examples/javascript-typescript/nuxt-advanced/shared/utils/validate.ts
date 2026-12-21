export interface NewProduct {
  name: string;
  priceCents: number;
}

export function validateProduct(body: unknown): NewProduct {
  const { name, priceCents } = (body ?? {}) as Record<string, unknown>;
  if (typeof name !== 'string' || name.trim().length < 2) throw new TypeError('name must have at least 2 characters');
  if (typeof priceCents !== 'number' || !Number.isInteger(priceCents) || priceCents < 0) {
    throw new TypeError('priceCents must be a non-negative integer');
  }
  return { name: name.trim(), priceCents };
}
