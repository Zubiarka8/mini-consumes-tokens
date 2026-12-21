import Link from "next/link";
import { formatPrice } from "../lib/money.ts";
import { STATUS_LABELS, type Order } from "../lib/orders.ts";

// Wide tables scroll inside their own box so the page never overflows horizontally.
export default function OrderTable({
  orders,
  showEmail = false,
  actions,
}: {
  orders: Order[];
  showEmail?: boolean;
  actions?: (order: Order) => React.ReactNode;
}) {
  return (
    <div className="overflow-x-auto rounded-lg border border-stone-200 bg-white">
      <table className="w-full min-w-[36rem] text-left text-sm">
        <thead className="bg-stone-100">
          <tr>
            <th
              scope="col"
              className="p-3"
            >
              Order
            </th>
            {showEmail && (
              <th
                scope="col"
                className="p-3"
              >
                Customer
              </th>
            )}
            <th
              scope="col"
              className="p-3"
            >
              Placed
            </th>
            <th
              scope="col"
              className="p-3"
            >
              Status
            </th>
            <th
              scope="col"
              className="p-3 text-right"
            >
              Total
            </th>
            {actions && (
              <th
                scope="col"
                className="p-3"
              >
                Actions
              </th>
            )}
          </tr>
        </thead>
        <tbody>
          {orders.map((order) => (
            <tr
              key={order.id}
              className="border-t border-stone-200 align-top"
            >
              <td className="p-3">
                <Link
                  className="link"
                  href={`/orders/${order.id}`}
                >
                  {order.number}
                </Link>
              </td>
              {showEmail && <td className="p-3">{order.email}</td>}
              <td className="p-3">{order.created_at.slice(0, 10)}</td>
              <td className="p-3">{STATUS_LABELS[order.status]}</td>
              <td className="p-3 text-right">
                {formatPrice(order.total_cents)}
              </td>
              {actions && <td className="p-3">{actions(order)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
