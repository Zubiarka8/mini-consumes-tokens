import Link from "next/link";

export default function Forbidden() {
  return (
    <section className="panel max-w-xl">
      <h1 className="text-2xl font-semibold">403 · Not allowed</h1>
      <p className="mt-2">Your account cannot open this page.</p>
      <Link
        className="link mt-4 inline-block"
        href="/"
      >
        Back to the shop
      </Link>
    </section>
  );
}
