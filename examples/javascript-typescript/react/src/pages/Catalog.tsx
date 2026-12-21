import { Link, useSearchParams } from "react-router";
import { ProductCard } from "../components/ProductCard";
import { Empty, ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import type { Category, ProductPage } from "../types";

export function Catalog() {
  const [params, setParams] = useSearchParams();
  const categories = useApi<Category[]>("/categories");
  const products = useApi<ProductPage>(`/products?${params}`);
  const update = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
    if (key !== "page") next.delete("page");
    setParams(next);
  };
  const page = products.data;
  return (
    <section>
      <h1>Catalog</h1>
      <form
        className="filters"
        role="search"
        onSubmit={(event) => {
          event.preventDefault();
          update("q", String(new FormData(event.currentTarget).get("q") ?? ""));
        }}
      >
        <label className="form-label d-block">
          Search{" "}
          <input
            className="form-control"
            name="q"
            type="search"
            defaultValue={params.get("q") ?? ""}
          />
        </label>
        <label className="form-label d-block">
          Category
          <select
            className="form-select"
            value={params.get("category") ?? ""}
            onChange={(event) => update("category", event.target.value)}
          >
            <option value="">All</option>
            {categories.data?.map((category) => (
              <option
                key={category.slug}
                value={category.slug}
              >
                {category.name}
              </option>
            ))}
          </select>
        </label>
        <label className="form-label d-block">
          Sort
          <select
            className="form-select"
            value={params.get("sort") ?? "name"}
            onChange={(event) => update("sort", event.target.value)}
          >
            <option value="name">Name</option>
            <option value="price">Price: low to high</option>
            <option value="-price">Price: high to low</option>
          </select>
        </label>
        <label className="form-check">
          <input
            className="form-check-input"
            type="checkbox"
            checked={params.get("inStock") === "1"}
            onChange={(event) =>
              update("inStock", event.target.checked ? "1" : "")
            }
          />{" "}
          In stock only
        </label>
        <button
          className="btn btn-primary"
          type="submit"
        >
          Search
        </button>
      </form>
      {products.loading && !page && <Loading />}
      {products.error && <ErrorState error={products.error} />}
      {page && !page.items.length && (
        <Empty>
          No products match. <Link to="/">Clear filters</Link>
        </Empty>
      )}
      <div className="grid">
        {page?.items.map((product) => (
          <ProductCard
            key={product.id}
            product={product}
          />
        ))}
      </div>
      {page && page.pages > 1 && (
        <nav
          className="pager"
          aria-label="Pages"
        >
          <button
            className="btn btn-primary"
            type="button"
            disabled={page.page <= 1}
            onClick={() => update("page", String(page.page - 1))}
          >
            Previous
          </button>
          <span>
            Page {page.page} of {page.pages} · {page.total} products
          </span>
          <button
            className="btn btn-primary"
            type="button"
            disabled={page.page >= page.pages}
            onClick={() => update("page", String(page.page + 1))}
          >
            Next
          </button>
        </nav>
      )}
    </section>
  );
}
