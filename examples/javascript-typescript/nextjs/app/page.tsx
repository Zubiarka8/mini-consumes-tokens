import Link from "next/link";
import ProductCard from "../components/ProductCard.tsx";
import Notice from "../components/Notice.tsx";
import { favoriteIds, listCategories, searchProducts } from "../lib/catalog.ts";
import { getDb } from "../lib/db.ts";
import { currentUser, param, type SearchParams } from "../lib/session.ts";

export default async function HomePage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const user = await currentUser();
  const favorites = user ? favoriteIds(getDb(), user.id) : new Set<number>();
  const featured = searchProducts({
    inStock: true,
    sort: "price-desc",
  }).items.slice(0, 3);
  return (
    <>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      <section className="mb-8 max-w-2xl">
        <h1 className="text-2xl font-semibold tracking-tight sm:text-3xl">
          Gear for desks, trails and kitchens
        </h1>
        <p className="mt-2 text-stone-700">
          Twelve well-made things, three categories. Members save on every order
          and get free shipping.
        </p>
        <ul className="mt-4 flex flex-wrap gap-2">
          {listCategories().map((category) => (
            <li key={category.id}>
              <Link
                className="btn"
                href={`/products?category=${category.slug}`}
              >
                {category.name}
              </Link>
            </li>
          ))}
          <li>
            <Link
              className="btn btn-primary"
              href="/products"
            >
              Browse all
            </Link>
          </li>
        </ul>
      </section>
      <h2 className="mb-3 text-lg font-semibold">Featured</h2>
      {featured.length === 0 ? (
        <p className="panel">
          The catalog is empty. Run <code>npm run seed</code> to load the sample
          shop.
        </p>
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {featured.map((product) => (
            <ProductCard
              key={product.id}
              product={product}
              favorite={favorites.has(product.id)}
              signedIn={Boolean(user)}
              back="/"
            />
          ))}
        </div>
      )}
    </>
  );
}
