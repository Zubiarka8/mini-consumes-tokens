import { advanceShipmentAction } from "../app/actions.ts";
import { STATUS_LABELS, TRANSITIONS, type OrderStatus } from "../lib/orders.ts";

export default function ShipmentButtons({
  orderId,
  status,
  back,
}: {
  orderId: number;
  status: OrderStatus;
  back: string;
}) {
  const next = TRANSITIONS[status];
  if (next.length === 0)
    return <span className="text-stone-500">No actions</span>;
  return (
    <div className="flex flex-wrap gap-2">
      {next.map((to) => (
        <form
          key={to}
          action={advanceShipmentAction}
        >
          <input
            type="hidden"
            name="orderId"
            value={orderId}
          />
          <input
            type="hidden"
            name="to"
            value={to}
          />
          <input
            type="hidden"
            name="back"
            value={back}
          />
          <button className={`btn ${to === "cancelled" ? "btn-danger" : ""}`}>
            {to === "cancelled"
              ? "Cancel"
              : `Mark ${STATUS_LABELS[to].toLowerCase()}`}
          </button>
        </form>
      ))}
    </div>
  );
}
