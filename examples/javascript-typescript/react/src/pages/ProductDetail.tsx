import { useState } from "react";
import { Link, useParams } from "react-router";
import { api, ApiError, formatMoney } from "../api/client";
import { Counter } from "../Counter";
import { FavoriteButton } from "../components/FavoriteButton";
import { ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import { useSession } from "../hooks/useSession";
import type { Cart, Product } from "../types";

export function ProductDetail() {
  const { slug = "" } = useParams();
  const product = useApi<Product>(`/products/${slug}`);
  const { refresh } = useSession();
  const [index, setIndex] = useState(0);
  const [quantity, setQuantity] = useState(1);
  const [feedback, setFeedback] = useState<{
    ok: boolean;
    text: string;
  } | null>(null);
  if (product.error) return <ErrorState error={product.error} />;
  if (!product.data) return <Loading />;
  const item = product.data;
  const image = item.images[index % item.images.length];
  const add = async () => {
    try {
      const cart = await api<Cart>(`/cart/${item.slug}`, "POST", { quantity });
      setFeedback({
        ok: true,
        text: `Added ${quantity} × ${item.name}. Cart has ${cart.count} items.`,
      });
      await refresh();
    } catch (reason) {
      setFeedback({ ok: false, text: (reason as ApiError).message });
    }
  };
  return (
    <article className="product">
      <figure className="gallery">
        <img
          src={image.path}
          alt={image.alt}
          onError={(event) => {
            event.currentTarget.src = "/placeholder.svg";
          }}
        />
        {image.credit && <figcaption>Photo: {image.credit}</figcaption>}
        {item.images.length > 1 && (
          <div className="thumbs">
            {item.images.map((thumb, position) => (
              <button
                type="button"
                key={thumb.path}
                aria-label={`Show photo ${position + 1}`}
                aria-current={position === index}
                onClick={() => setIndex(position)}
              >
                <img
                  src={thumb.path}
                  alt=""
                />
              </button>
            ))}
          </div>
        )}
      </figure>
      <div>
        <p>
          <Link to={`/?category=${item.category}`}>← {item.category}</Link>
        </p>
        <h1>
          {item.name}{" "}
          {item.membersOnly && (
            <span className="badge rounded-pill text-bg-info">
              Members only
            </span>
          )}
        </h1>
        <p className="price">{formatMoney(item.priceCents)}</p>
        <p>{item.description}</p>
        <p className={item.stock ? "text-body-secondary" : "text-danger"}>
          {item.stock ? `${item.stock} in stock` : "Out of stock"}
        </p>
        {item.stock > 0 && (
          <p className="actions">
            <Counter
              count={Math.min(quantity, item.stock)}
              max={item.stock}
              onChange={setQuantity}
            />
            <button
              className="btn btn-primary"
              type="button"
              onClick={add}
            >
              Add to cart
            </button>
          </p>
        )}
        {feedback && (
          <p
            role="status"
            className={feedback.ok ? "text-success" : "text-danger"}
          >
            {feedback.text}
          </p>
        )}
        <FavoriteButton product={item} />
      </div>
    </article>
  );
}
