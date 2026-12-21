import { useState } from "react";
import { Link } from "react-router";
import { api, ApiError } from "../api/client";
import { useSession } from "../hooks/useSession";
import type { Product } from "../types";

export function FavoriteButton({ product }: { product: Product }) {
  const { user } = useSession();
  const [favorite, setFavorite] = useState(product.favorite);
  const [error, setError] = useState("");
  if (!user)
    return (
      <Link
        className="btn btn-outline-danger"
        to={`/login?next=/products/${product.slug}`}
      >
        Log in to save
      </Link>
    );
  const toggle = async () => {
    try {
      await api(`/favorites/${product.slug}`, favorite ? "DELETE" : "PUT", {});
      setFavorite(!favorite);
      setError("");
    } catch (reason) {
      setError((reason as ApiError).message);
    }
  };
  return (
    <>
      <button
        type="button"
        className="btn btn-outline-danger"
        aria-pressed={favorite}
        onClick={toggle}
      >
        {favorite ? "♥ Saved" : "♡ Save"}
      </button>
      {error && (
        <span
          role="alert"
          className="text-danger"
        >
          {error}
        </span>
      )}
    </>
  );
}
