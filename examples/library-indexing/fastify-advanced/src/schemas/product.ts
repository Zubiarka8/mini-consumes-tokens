export const productSchema = {
  $id: 'product',
  type: 'object',
  required: ['id', 'name', 'priceCents'],
  properties: {
    id: { type: 'string' },
    name: { type: 'string', minLength: 1 },
    priceCents: { type: 'integer', minimum: 0 },
  },
} as const;

export const newProductSchema = {
  type: 'object',
  required: ['name', 'priceCents'],
  additionalProperties: false,
  properties: {
    name: { type: 'string', minLength: 1 },
    priceCents: { type: 'integer', minimum: 0 },
  },
} as const;
