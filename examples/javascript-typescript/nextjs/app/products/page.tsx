import Link from "next/link";
import ProductCard from "../../components/ProductCard.tsx";
import Notice from "../../components/Notice.tsx";
import { favoriteIds, listCategories, type Sort } from "../../lib/catalog.ts";
import { getDb } from "../../lib/db.ts";
import { searchProducts } from "../../lib/products.ts";
import { currentUser, param, type SearchParams } from "../../lib/session.ts";

export const metadata = { title: "Catalog" };
const SORTS: [Sort, string][] = [
  ["name", "Name"],
  ["price-asc", "Price: low to high"],
  ["price-desc", "Price: high to low"],
];

export default async function ProductsPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const query = {
    q: param(params, "q"),
    category: param(params, "category"),
    inStock: param(params, "inStock") === "1",
    sort: (SORTS.some(([value]) => value === param(params, "sort"))
      ? param(params, "sort")
      : "name") as Sort,
    page: Number(param(params, "page")) || 1,
  };
  const result = searchProducts(query);
  const user = await currentUser();
  const favorites = user ? favoriteIds(getDb(), user.id) : new Set<number>();
  const pageHref = (page: number) =>
    `/products?${new URLSearchParams({
      ...query,
      inStock: query.inStock ? "1" : "",
      page: String(page),
    })}`;
  const back = pageHref(result.page);
  return (
    <>
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">Catalog</h1>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      <form
        role="search"
        className="panel mb-6 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-
          cols-[2fr_1fr_1fr_auto_auto] lg:items-end"
      >
        <label>
          <span className="label">Search</span>
          <input
            className="field"
            type="search"
            name="q"
            defaultValue={query.q}
            placeholder="Name or description"
          />
        </label>
        <label>
          <span className="label">Category</span>
          <select
            className="field"
            name="category"
            defaultValue={query.category}
          >
            <option value="">All categories</option>
            {listCategories().map((category) => (
              <option
                key={category.id}
                value={category.slug}
              >
                {category.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span className="label">Sort</span>
          <select
            className="field"
            name="sort"
            defaultValue={query.sort}
          >
            {SORTS.map(([value, label]) => (
              <option
                key={value}
                value={value}
              >
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="flex min-h-11 items-center gap-2">
          <input
            type="checkbox"
            name="inStock"
            value="1"
            defaultChecked={query.inStock}
            className="size-5 accent-emerald-800"
          />{" "}
          In stock only
        </label>
        <button className="btn btn-primary">Apply</button>
      </form>
      <p
        className="mb-3 text-sm text-stone-600"
        role="status"
      >
        {result.total} {result.total === 1 ? "product" : "products"}
      </p>
      {result.items.length === 0 ? (
        <p className="panel">
          No products match.{" "}
          <Link
            className="link"
            href="/products"
          >
            Clear the filters
          </Link>
          .
        </p>
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {result.items.map((product) => (
            <ProductCard
              key={product.id}
              product={product}
              favorite={favorites.has(product.id)}
              signedIn={Boolean(user)}
              back={back}
            />
          ))}
        </div>
      )}
      {result.pages > 1 && (
        <nav
          aria-label="Pages"
          className="mt-6 flex flex-wrap items-center justify-center gap-2"
        >
          {Array.from({ length: result.pages }, (_, index) => index + 1).map(
            (page) => (
              <Link
                key={page}
                href={pageHref(page)}
                className={`btn ${page === result.page ? "btn-primary" : ""}`}
                aria-current={page === result.page ? "page" : undefined}
              >
                Page {page}
              </Link>
            ),
          )}
        </nav>
      )}
    </>
  );
}
