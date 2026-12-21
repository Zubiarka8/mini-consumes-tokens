import Link from "next/link";

export default function NotFound() {
  return (
    <section className="panel max-w-xl">
      <h1 className="text-2xl font-semibold">404 · Not found</h1>
      <p className="mt-2">That page or product does not exist.</p>
      <Link
        className="link mt-4 inline-block"
        href="/products"
      >
        Browse the catalog
      </Link>
    </section>
  );
}
