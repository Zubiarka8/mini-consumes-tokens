'use client';

export default function ShopError({ error, reset }: { error: Error & { digest?: string }; reset: () => void }) {
  return (
    <div role="alert">
      <p>Something went wrong{error.digest ? ` (${error.digest})` : ''}.</p>
      <button onClick={() => reset()}>Try again</button>
    </div>
  );
}
