export const productParams = {
  type: 'object',
  required: ['id'],
  properties: { id: { type: 'string', pattern: '^p[0-9]+$' } },
};

export const productBody = {
  type: 'object',
  required: ['name', 'price'],
  properties: {
    name: { type: 'string', minLength: 1 },
    price: { type: 'number', minimum: 0 },
  },
};
