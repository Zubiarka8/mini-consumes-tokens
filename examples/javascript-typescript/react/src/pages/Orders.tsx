import { ErrorState, Loading } from "../components/Status";
import { OrderTable } from "../components/OrderTable";
import { useApi } from "../hooks/useApi";
import type { OrderSummary } from "../types";

export function Orders() {
  const orders = useApi<OrderSummary[]>("/orders");
  if (orders.error) return <ErrorState error={orders.error} />;
  if (!orders.data) return <Loading />;
  return (
    <section>
      <h1>Your orders</h1>
      <OrderTable orders={orders.data} />
    </section>
  );
}
