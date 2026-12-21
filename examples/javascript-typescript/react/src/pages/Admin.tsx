import { useSearchParams } from "react-router";
import { api } from "../api/client";
import { OrderTable } from "../components/OrderTable";
import { ErrorState, Empty, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import { useSession } from "../hooks/useSession";
import { useSubmit } from "../hooks/useSubmit";
import type { OrderSummary, ReturnRequest } from "../types";

export function Admin() {
  const [params, setParams] = useSearchParams();
  const { user } = useSession();
  const orders = useApi<OrderSummary[]>(`/orders?${params}`);
  const returns = useApi<ReturnRequest[]>(
    user?.role === "manager" ? "/admin/returns" : null,
  );
  const act = useSubmit(async (path: string, body: object) => {
    await api(path, "POST", body);
    returns.reload();
    orders.reload();
  });
  return (
    <section>
      <h1>Admin</h1>
      <form
        className="filters"
        role="search"
        onSubmit={(event) => {
          event.preventDefault();
          setParams(
            new URLSearchParams(
              new FormData(event.currentTarget) as unknown as Record<
                string,
                string
              >,
            ),
          );
        }}
      >
        <label className="form-label d-block">
          Order or email{" "}
          <input
            className="form-control"
            name="q"
            type="search"
            defaultValue={params.get("q") ?? ""}
          />
        </label>
        <label className="form-label d-block">
          Shipment
          <select
            className="form-select"
            name="status"
            defaultValue={params.get("status") ?? ""}
          >
            {[
              "",
              "pending",
              "packed",
              "in_transit",
              "delivered",
              "cancelled",
            ].map((s) => (
              <option
                key={s}
                value={s}
              >
                {s.replace("_", " ") || "Any"}
              </option>
            ))}
          </select>
        </label>
        <button
          className="btn btn-primary"
          type="submit"
        >
          Filter
        </button>
      </form>
      {orders.error ? (
        <ErrorState error={orders.error} />
      ) : orders.data ? (
        <OrderTable
          orders={orders.data}
          showEmail
        />
      ) : (
        <Loading />
      )}
      {user?.role === "manager" && (
        <>
          <h2>Returns awaiting a decision</h2>
          {returns.data && !returns.data.length && (
            <Empty>No open returns.</Empty>
          )}
          <ul>
            {returns.data?.map((request) => (
              <li key={request.id}>
                {request.number} · #{request.id}: {request.reason}{" "}
                <button
                  className="btn btn-primary"
                  type="button"
                  onClick={() =>
                    act.submit(`/admin/returns/${request.id}`, {
                      approve: true,
                    })
                  }
                >
                  Approve and refund
                </button>{" "}
                <button
                  type="button"
                  className="btn btn-outline-primary"
                  onClick={() =>
                    act.submit(`/admin/returns/${request.id}`, {
                      approve: false,
                    })
                  }
                >
                  Reject
                </button>
              </li>
            ))}
          </ul>
          <h2>Restock</h2>
          <form
            className="filters"
            onSubmit={(event) => {
              event.preventDefault();
              const form = new FormData(event.currentTarget);
              act.submit(`/admin/products/${form.get("slug")}/restock`, {
                quantity: Number(form.get("quantity")),
              });
            }}
          >
            <label className="form-label d-block">
              Product slug{" "}
              <input
                className="form-control"
                name="slug"
                required
                placeholder="brass-pencil-case"
              />
            </label>
            <label className="form-label d-block">
              Quantity{" "}
              <input
                className="form-control"
                name="quantity"
                type="number"
                min={1}
                required
                defaultValue={5}
              />
            </label>
            <button
              className="btn btn-primary"
              type="submit"
            >
              Restock
            </button>
          </form>
        </>
      )}
      {act.error && (
        <p
          role="alert"
          className="text-danger"
        >
          {act.error}
        </p>
      )}
    </section>
  );
}
