import { Link } from "react-router";
import { ProductCard } from "../components/ProductCard";
import { Empty, ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import type { Product } from "../types";

export function Favorites() {
  const favorites = useApi<Product[]>("/favorites");
  if (favorites.error) return <ErrorState error={favorites.error} />;
  if (!favorites.data) return <Loading />;
  return (
    <section>
      <h1>Favorites</h1>
      {!favorites.data.length && (
        <Empty>
          Nothing saved yet. <Link to="/">Browse the catalog</Link>
        </Empty>
      )}
      <div className="grid">
        {favorites.data.map((product) => (
          <ProductCard
            key={product.id}
            product={product}
          />
        ))}
      </div>
    </section>
  );
}
