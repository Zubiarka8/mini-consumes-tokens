"use client";

export default function ErrorPage({
  reset,
}: {
  error: Error;
  reset: () => void;
}) {
  return (
    <section
      role="alert"
      className="panel max-w-xl"
    >
      <h1 className="text-2xl font-semibold">Something went wrong</h1>
      <p className="mt-2">Nothing was charged. Try again.</p>
      <button
        className="btn mt-4"
        onClick={reset}
      >
        Try again
      </button>
    </section>
  );
}
