import { useLocation, useParams } from "react-router";
import { api, formatMoney } from "../api/client";
import { ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import { useSession } from "../hooks/useSession";
import { useSubmit } from "../hooks/useSubmit";
import type { Order, ShipmentStatus } from "../types";

const NEXT: Partial<Record<ShipmentStatus, ShipmentStatus>> = {
  pending: "packed",
  packed: "in_transit",
  in_transit: "delivered",
};

export function OrderDetail() {
  const { number = "" } = useParams();
  const order = useApi<Order>(`/orders/${number}`);
  const { user } = useSession();
  const placed = Boolean(
    (useLocation().state as { placed?: boolean } | null)?.placed,
  );
  const act = useSubmit(async (path: string, body: object) => {
    await api(path, "POST", body);
    order.reload();
  });
  if (order.error) return <ErrorState error={order.error} />;
  if (!order.data) return <Loading />;
  const data = order.data;
  const next = NEXT[data.shipment_status];
  const owner = user?.email === data.email;
  const canReturn =
    owner &&
    data.status === "delivered" &&
    data.returnDeadline !== null &&
    new Date(data.returnDeadline) > new Date();
  return (
    <section>
      {placed && (
        <p
          className="text-success"
          role="status"
        >
          Thanks! Order {data.number} is confirmed; a confirmation email was
          queued.
        </p>
      )}
      <h1>Order {data.number}</h1>
      <p>
        Status:{" "}
        <span
          className={`badge rounded-pill text-bg-secondary status-${data.shipment_status}`}
        >
          {data.shipment_status.replace("_", " ")}
        </span>
        {data.tracking_number && <> · Tracking {data.tracking_number}</>}
      </p>
      <p className="text-body-secondary">
        Ship to {data.address} · Return policy v{data.policy_version}
        {data.returnDeadline && (
          <> · Returns until {data.returnDeadline.slice(0, 10)}</>
        )}
      </p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          const quantities = Object.fromEntries(
            data.lines.map((line) => [
              line.id,
              Number(form.get(`line-${line.id}`) ?? 0),
            ]),
          );
          act.submit(`/orders/${data.number}/returns`, {
            quantities,
            reason: form.get("reason"),
          });
        }}
      >
        <div className="table-responsive">
          <table className="table align-middle">
            <thead>
              <tr>
                <th>Item</th>
                <th>Unit</th>
                <th>Qty</th>
                <th>Returned</th>
                {canReturn && <th>Return</th>}
              </tr>
            </thead>
            <tbody>
              {data.lines.map((line) => (
                <tr key={line.id}>
                  <td>{line.product_name}</td>
                  <td>{formatMoney(line.unit_price_cents)}</td>
                  <td>{line.quantity}</td>
                  <td>{line.returned_quantity}</td>
                  {canReturn && (
                    <td>
                      <input
                        className="form-control"
                        aria-label={`Return ${line.product_name}`}
                        name={`line-${line.id}`}
                        type="number"
                        min={0}
                        max={line.quantity - line.returned_quantity}
                        defaultValue={0}
                      />
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <dl className="quote">
          <dt>Subtotal</dt>
          <dd>{formatMoney(data.subtotal_cents)}</dd>
          <dt>Discounts{data.coupon_code && ` (${data.coupon_code})`}</dt>
          <dd>−{formatMoney(data.discount_cents)}</dd>
          <dt>Shipping</dt>
          <dd>{formatMoney(data.shipping_cents)}</dd>
          <dt>Total paid</dt>
          <dd>
            <strong>{formatMoney(data.total_cents)}</strong>
          </dd>
          {data.refunded_cents > 0 && (
            <>
              <dt>Refunded</dt>
              <dd>{formatMoney(data.refunded_cents)}</dd>
            </>
          )}
        </dl>
        {canReturn && (
          <>
            <label className="form-label d-block">
              Reason for return{" "}
              <input
                className="form-control"
                name="reason"
                required
              />
            </label>
            <button
              className="btn btn-primary"
              type="submit"
            >
              Request return
            </button>
          </>
        )}
      </form>
      {act.error && (
        <p
          role="alert"
          className="text-danger"
        >
          {act.error}
        </p>
      )}
      <p className="actions">
        {(owner || user?.role === "manager") &&
          ["pending", "packed"].includes(data.shipment_status) && (
            <button
              type="button"
              className="btn btn-outline-primary"
              onClick={() => act.submit(`/orders/${data.number}/cancel`, {})}
            >
              Cancel order
            </button>
          )}
        {user?.role !== "customer" && next && (
          <button
            className="btn btn-primary"
            type="button"
            onClick={() =>
              act.submit(`/admin/orders/${data.number}/shipment`, {
                status: next,
              })
            }
          >
            Mark {next.replace("_", " ")}
          </button>
        )}
      </p>
      <h2>Tracking</h2>
      <ol className="timeline">
        {data.events.map((event, i) => (
          <li key={i}>
            <strong>{event.status.replace("_", " ")}</strong> · {event.note} ·{" "}
            {event.created_at.slice(0, 16).replace("T", " ")}
          </li>
        ))}
      </ol>
      {data.returns.length > 0 && (
        <>
          <h2>Returns</h2>
          <ul>
            {data.returns.map((request) => (
              <li key={request.id}>
                #{request.id} {request.status}: {request.reason}
                {request.refund_cents !== null &&
                  ` · refunded ${formatMoney(request.refund_cents)}`}
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}
