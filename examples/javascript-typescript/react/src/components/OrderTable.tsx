import { Link } from "react-router";
import { formatMoney } from "../api/client";
import type { OrderSummary } from "../types";
import { Empty } from "./Status";

export function OrderTable({
  orders,
  showEmail = false,
}: {
  orders: OrderSummary[];
  showEmail?: boolean;
}) {
  if (!orders.length) return <Empty>No orders found.</Empty>;
  return (
    <div className="table-responsive">
      <table className="table align-middle">
        <thead>
          <tr>
            <th>Order</th>
            {showEmail && <th>Customer</th>}
            <th>Placed</th>
            <th>Shipment</th>
            <th>Total</th>
          </tr>
        </thead>
        <tbody>
          {orders.map((order) => (
            <tr key={order.number}>
              <td>
                <Link to={`/orders/${order.number}`}>{order.number}</Link>
              </td>
              {showEmail && <td>{order.email}</td>}
              <td>{order.created_at.slice(0, 10)}</td>
              <td>
                <span
                  className={`badge rounded-pill text-bg-secondary status-${order.shipment_status}`}
                >
                  {order.shipment_status.replace("_", " ")}
                </span>
              </td>
              <td>{formatMoney(order.total_cents)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
