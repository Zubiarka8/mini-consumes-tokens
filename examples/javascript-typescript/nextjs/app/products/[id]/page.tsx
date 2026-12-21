import Link from "next/link";
import { notFound } from "next/navigation";
import Notice from "../../../components/Notice.tsx";
import ProductActions from "../../../components/ProductActions.tsx";
import ProductImage from "../../../components/ProductImage.tsx";
import { coverImage, favoriteIds } from "../../../lib/catalog.ts";
import { getDb } from "../../../lib/db.ts";
import { findProduct, formatPrice } from "../../../lib/products.ts";
import { currentUser, param, type SearchParams } from "../../../lib/session.ts";

export default async function ProductPage({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>;
  searchParams: SearchParams;
}) {
  const { id } = await params;
  const query = await searchParams;
  const product = findProduct(id);
  if (!product) notFound();
  const user = await currentUser();
  const requested = Number(param(query, "image"));
  const index =
    Number.isInteger(requested) &&
    requested >= 0 &&
    requested < product.images.length
      ? requested
      : 0;
  const back = `/products/${product.slug}`;
  return (
    <>
      <nav
        aria-label="Breadcrumb"
        className="mb-4 text-sm"
      >
        <Link
          className="link"
          href="/products"
        >
          Catalog
        </Link>{" "}
        /{" "}
        <Link
          className="link"
          href={`/products?category=${product.category_slug}`}
        >
          {product.category}
        </Link>
      </nav>
      <Notice
        notice={param(query, "notice")}
        error={param(query, "error")}
      />
      <div className="grid grid-cols-1 gap-6 md:grid-cols-2 lg:gap-10">
        <section aria-label="Photos">
          <ProductImage
            image={product.images[index] ?? coverImage(product)}
            sizes="(min-width: 768px) 45vw, 92vw"
            priority
          />
          {product.images.length > 1 && (
            <ul className="mt-3 grid grid-cols-4 gap-2">
              {product.images.map((image, position) => (
                <li key={image.file}>
                  <Link
                    href={`${back}?image=${position}`}
                    aria-label={`Show photo ${position + 1}: ${image.alt}`}
                    aria-current={position === index ? "true" : undefined}
                    className={`block rounded-md border-2 ${
                      position === index
                        ? "border-emerald-800"
                        : "border-transparent"
                    }`}
                  >
                    <ProductImage
                      image={{ ...image, alt: "" }}
                      sizes="120px"
                    />
                  </Link>
                </li>
              ))}
            </ul>
          )}
        </section>
        <section className="flex flex-col gap-4">
          <h1 className="text-2xl font-semibold tracking-tight sm:text-3xl">
            {product.name}
          </h1>
          <p className="text-2xl font-semibold">
            {formatPrice(product.price_cents)}
          </p>
          <p className="text-stone-700">{product.description}</p>
          <p className="flex flex-wrap gap-2">
            <span className="badge">
              {product.stock > 0 ? `${product.stock} in stock` : "Out of stock"}
            </span>
            {product.members_only ? (
              <span className="badge">Members only</span>
            ) : null}
          </p>
          <ProductActions
            productId={product.id}
            inStock={product.stock > 0}
            favorite={
              user ? favoriteIds(getDb(), user.id).has(product.id) : false
            }
            signedIn={Boolean(user)}
            back={back}
            quantity
            max={product.stock}
          />
        </section>
      </div>
    </>
  );
}
