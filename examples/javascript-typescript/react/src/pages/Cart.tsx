import { Link, useNavigate } from "react-router";
import { api, formatMoney } from "../api/client";
import { Counter } from "../Counter";
import { QuoteTable } from "../components/QuoteTable";
import { Empty, ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import { useSession } from "../hooks/useSession";
import { useSubmit } from "../hooks/useSubmit";
import type { Cart as CartData } from "../types";

export function Cart() {
  const cart = useApi<CartData>("/cart");
  const { user, refresh } = useSession();
  const navigate = useNavigate();
  const change = useSubmit(async (slug: string, quantity: number) => {
    cart.setData(await api<CartData>(`/cart/${slug}`, "PUT", { quantity }));
    await refresh();
  });
  const empty = useSubmit(async () => {
    cart.setData(await api<CartData>("/cart", "DELETE", {}));
    await refresh();
  });
  if (cart.error) return <ErrorState error={cart.error} />;
  if (!cart.data) return <Loading />;
  if (!cart.data.lines.length)
    return (
      <section>
        <h1>Cart</h1>
        <Empty>
          Your cart is empty. <Link to="/">Browse the catalog</Link>
        </Empty>
      </section>
    );
  return (
    <section>
      <h1>Cart</h1>
      <div className="table-responsive">
        <table className="table align-middle">
          <thead>
            <tr>
              <th>Product</th>
              <th>Price</th>
              <th>Quantity</th>
              <th>Line total</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {cart.data.lines.map((line) => (
              <tr key={line.productId}>
                <td>
                  <Link to={`/products/${line.slug}`}>{line.name}</Link>
                </td>
                <td>{formatMoney(line.priceCents)}</td>
                <td>
                  <Counter
                    count={line.quantity}
                    max={line.stock}
                    onChange={(quantity) => change.submit(line.slug, quantity)}
                  />
                </td>
                <td>{formatMoney(line.priceCents * line.quantity)}</td>
                <td>
                  <button
                    type="button"
                    className="btn btn-link"
                    onClick={() => change.submit(line.slug, 0)}
                  >
                    Remove
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {(change.error || empty.error) && (
        <p
          role="alert"
          className="text-danger"
        >
          {change.error || empty.error}
        </p>
      )}
      <QuoteTable quote={cart.data.quote} />
      <p className="actions">
        <button
          type="button"
          className="btn btn-outline-primary"
          onClick={() => empty.submit()}
        >
          Empty cart
        </button>
        <button
          className="btn btn-primary"
          type="button"
          onClick={() => navigate(user ? "/checkout" : "/login?next=/checkout")}
        >
          {user ? "Go to checkout" : "Log in to check out"}
        </button>
      </p>
    </section>
  );
}
