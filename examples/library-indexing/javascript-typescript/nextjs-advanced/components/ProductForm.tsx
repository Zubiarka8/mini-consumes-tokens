'use client';

import { useActionState } from 'react';
import { createProduct, type CreateProductState } from '../app/actions.ts';

const initialState: CreateProductState = { errors: {} };

export function ProductForm() {
  const [state, formAction, pending] = useActionState(createProduct, initialState);
  return (
    <form action={formAction}>
      <label>
        Name <input name="name" required />
      </label>
      {state.errors.name && <p role="alert">{state.errors.name}</p>}
      <label>
        Price (cents) <input name="price" type="number" min="0" required />
      </label>
      {state.errors.priceCents && <p role="alert">{state.errors.priceCents}</p>}
      <button disabled={pending}>{pending ? 'Saving…' : 'Create'}</button>
    </form>
  );
}
