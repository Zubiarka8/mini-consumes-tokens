import Link from "next/link";
import Notice from "../../components/Notice.tsx";
import OrderTable from "../../components/OrderTable.tsx";
import { getDb } from "../../lib/db.ts";
import { listOrders } from "../../lib/orders.ts";
import { param, requireUser, type SearchParams } from "../../lib/session.ts";

export const metadata = { title: "Orders" };

export default async function OrdersPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const user = await requireUser("/orders");
  const orders = listOrders(getDb(), { userId: user.id });
  return (
    <>
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">My orders</h1>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      {orders.length === 0 ? (
        <p className="panel">
          No orders yet.{" "}
          <Link
            className="link"
            href="/products"
          >
            Start shopping
          </Link>
          .
        </p>
      ) : (
        <OrderTable orders={orders} />
      )}
    </>
  );
}
