import Link from "next/link";
import ProductActions from "./ProductActions.tsx";
import ProductImage from "./ProductImage.tsx";
import { coverImage, formatPrice, type Product } from "../lib/products.ts";

export default function ProductCard({
  product,
  favorite = false,
  signedIn = false,
  back = "/products",
}: {
  product: Product;
  favorite?: boolean;
  signedIn?: boolean;
  back?: string;
}) {
  return (
    <article className="flex flex-col gap-3 rounded-lg border border-stone-200 bg-white p-3">
      <Link
        href={`/products/${product.slug}`}
        className="focus-visible:outline-2 focus-visible:outline-emerald-700"
      >
        <ProductImage
          image={coverImage(product)}
          sizes="(min-width: 1024px) 30vw, (min-width: 640px) 45vw, 92vw"
        />
      </Link>
      <div className="flex flex-1 flex-col gap-1">
        <h2 className="text-base font-semibold">
          <Link
            className="link text-stone-900"
            href={`/products/${product.slug}`}
          >
            {product.name}
          </Link>
        </h2>
        <p className="text-sm text-stone-600">{product.description}</p>
        <p className="mt-auto flex flex-wrap items-center gap-2 pt-1">
          <span className="font-semibold">
            {formatPrice(product.price_cents)}
          </span>
          {product.members_only ? (
            <span className="badge">Members only</span>
          ) : null}
          {product.stock === 0 ? (
            <span className="badge">Out of stock</span>
          ) : null}
        </p>
      </div>
      <ProductActions
        productId={product.id}
        inStock={product.stock > 0}
        favorite={favorite}
        signedIn={signedIn}
        back={back}
      />
    </article>
  );
}
