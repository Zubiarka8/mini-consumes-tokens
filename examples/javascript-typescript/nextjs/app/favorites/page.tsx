import Link from "next/link";
import Notice from "../../components/Notice.tsx";
import ProductCard from "../../components/ProductCard.tsx";
import { listFavorites } from "../../lib/catalog.ts";
import { getDb } from "../../lib/db.ts";
import { param, requireUser, type SearchParams } from "../../lib/session.ts";

export const metadata = { title: "Favorites" };

export default async function FavoritesPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const user = await requireUser("/favorites");
  const products = listFavorites(getDb(), user.id);
  return (
    <>
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">Favorites</h1>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      {products.length === 0 ? (
        <p className="panel">
          Nothing saved yet. Use ♡ Save on any product in the{" "}
          <Link
            className="link"
            href="/products"
          >
            catalog
          </Link>
          .
        </p>
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {products.map((product) => (
            <ProductCard
              key={product.id}
              product={product}
              favorite
              signedIn
              back="/favorites"
            />
          ))}
        </div>
      )}
    </>
  );
}
