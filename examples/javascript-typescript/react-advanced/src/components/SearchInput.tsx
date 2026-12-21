import type { ComponentProps } from 'react';

// React 19: `ref` is an ordinary prop for function components.
export function SearchInput({ ref, ...props }: ComponentProps<'input'>) {
  return <input ref={ref} type="search" name="q" {...props} />;
}
