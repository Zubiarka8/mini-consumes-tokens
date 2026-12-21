import { Link } from "react-router";
import { formatMoney } from "../api/client";
import type { Product } from "../types";
import { FavoriteButton } from "./FavoriteButton";

export function ProductCard({ product }: { product: Product }) {
  const [image] = product.images;
  return (
    <article className="card h-100">
      <Link
        to={`/products/${product.slug}`}
        className="text-reset text-decoration-none"
      >
        <img
          className="card-img-top"
          src={image.path}
          alt={image.alt}
          loading="lazy"
          width={800}
          height={600}
          onError={(event) => {
            event.currentTarget.src = "/placeholder.svg";
          }}
        />
        <h2 className="card-title h5 px-3 pt-3 mb-1">{product.name}</h2>
      </Link>
      <div className="card-body d-flex flex-column pt-0">
        <p className="fw-semibold mb-2">
          {formatMoney(product.priceCents)}
          {product.membersOnly && (
            <span className="badge rounded-pill text-bg-info ms-2">
              Members
            </span>
          )}
        </p>
        <p className="card-text">{product.description}</p>
        <p className={product.stock ? "text-body-secondary" : "text-danger"}>
          {product.stock ? `${product.stock} in stock` : "Out of stock"}
        </p>
        <div className="mt-auto">
          <FavoriteButton product={product} />
        </div>
      </div>
    </article>
  );
}
