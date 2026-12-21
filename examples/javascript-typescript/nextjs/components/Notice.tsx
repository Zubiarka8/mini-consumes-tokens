export default function Notice({
  notice,
  error,
}: {
  notice?: string;
  error?: string;
}) {
  if (error)
    return (
      <p
        role="alert"
        className="mb-4 rounded-md border border-red-300 bg-red-50 px-4 py-3 text-red-900"
      >
        {error}
      </p>
    );
  if (notice)
    return (
      <p
        role="status"
        className="mb-4 rounded-md border border-emerald-300 bg-emerald-50 px-4
          py-3 text-emerald-900"
      >
        {notice}
      </p>
    );
  return null;
}
