import { forbidden, notFound } from "next/navigation";
import Notice from "../../../components/Notice.tsx";
import ShipmentButtons from "../../../components/ShipmentButtons.tsx";
import { cancelOrderAction, requestReturnAction } from "../../actions.ts";
import { isStaff } from "../../../lib/auth.ts";
import { getDb } from "../../../lib/db.ts";
import { formatPrice } from "../../../lib/money.ts";
import {
  canViewOrder,
  getOrder,
  returnDeadline,
  STATUS_LABELS,
  TRANSITIONS,
} from "../../../lib/orders.ts";
import { param, requireUser, type SearchParams } from "../../../lib/session.ts";

export default async function OrderPage({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>;
  searchParams: SearchParams;
}) {
  const { id } = await params;
  const query = await searchParams;
  const user = await requireUser(`/orders/${id}`);
  const order = getOrder(getDb(), Number(id));
  if (!order) notFound();
  if (!canViewOrder(user, order)) forbidden();
  const back = `/orders/${order.id}`;
  const deadline = returnDeadline(order);
  const canReturn =
    order.user_id === user.id &&
    order.status === "delivered" &&
    deadline !== null &&
    deadline > new Date() &&
    order.lines.some((line) => line.returnable > 0);
  return (
    <>
      <h1 className="mb-1 text-2xl font-semibold tracking-tight">
        Order {order.number}
      </h1>
      <p className="mb-4 text-stone-600">
        {STATUS_LABELS[order.status]} · placed {order.created_at.slice(0, 10)}
        {order.tracking_number ? ` · tracking ${order.tracking_number}` : ""}
      </p>
      <Notice
        notice={param(query, "notice")}
        error={param(query, "error")}
      />
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[2fr_1fr]">
        <section className="flex flex-col gap-4">
          <form
            action={requestReturnAction}
            className="panel flex flex-col gap-3"
          >
            <input
              type="hidden"
              name="orderId"
              value={order.id}
            />
            <input
              type="hidden"
              name="back"
              value={back}
            />
            <h2 className="text-lg font-semibold">Items</h2>
            <ul className="flex flex-col divide-y divide-stone-200">
              {order.lines.map((line) => (
                <li
                  key={line.id}
                  className="flex flex-wrap items-end justify-between gap-3 py-3"
                >
                  <div>
                    <p className="font-medium">
                      {line.quantity} × {line.name}
                    </p>
                    <p className="text-sm text-stone-600">
                      {formatPrice(line.unit_price_cents)} each · paid{" "}
                      {formatPrice(line.paid_cents)}
                    </p>
                  </div>
                  {canReturn && line.returnable > 0 && (
                    <label className="w-28">
                      <span className="label">Return qty</span>
                      <input
                        className="field"
                        type="number"
                        name={`qty-${line.id}`}
                        min={0}
                        max={line.returnable}
                        defaultValue={0}
                        inputMode="numeric"
                      />
                    </label>
                  )}
                </li>
              ))}
            </ul>
            {canReturn && (
              <>
                <p className="text-sm text-stone-600">
                  Policy v{order.policy.version}: returns until{" "}
                  {deadline!.toISOString().slice(0, 10)},{" "}
                  {order.policy.restocking_fee_percent}% restocking fee,
                  refunded in proportion to what you paid.
                </p>
                <button className="btn w-fit">Request return</button>
              </>
            )}
          </form>
          <section
            className="panel"
            aria-labelledby="tracking"
          >
            <h2
              id="tracking"
              className="mb-2 text-lg font-semibold"
            >
              Tracking
            </h2>
            <ol className="flex flex-col gap-2 border-l-2 border-stone-200 pl-4">
              {order.events.map((item, index) => (
                <li key={index}>
                  <span className="font-medium">{item.note}</span>{" "}
                  <span className="text-sm text-stone-600">
                    {item.created_at.slice(0, 16).replace("T", " ")}
                  </span>
                </li>
              ))}
            </ol>
          </section>
          {order.returns.length > 0 && (
            <section
              className="panel"
              aria-labelledby="returns"
            >
              <h2
                id="returns"
                className="mb-2 text-lg font-semibold"
              >
                Returns
              </h2>
              <ul className="flex flex-col gap-1">
                {order.returns.map((item) => (
                  <li key={item.id}>
                    #{item.id}: {item.items} · {item.status} ·{" "}
                    {formatPrice(item.refund_cents)}
                  </li>
                ))}
              </ul>
            </section>
          )}
        </section>
        <aside className="panel flex h-fit flex-col gap-3">
          <dl className="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm">
            <dt>Subtotal</dt>
            <dd className="text-right">{formatPrice(order.subtotal_cents)}</dd>
            <dt>Discounts</dt>
            <dd className="text-right">−{formatPrice(order.discount_cents)}</dd>
            <dt>Shipping</dt>
            <dd className="text-right">{formatPrice(order.shipping_cents)}</dd>
            <dt className="font-semibold">Paid</dt>
            <dd className="text-right font-semibold">
              {formatPrice(order.total_cents)}
            </dd>
            <dt>Refunded</dt>
            <dd className="text-right">{formatPrice(order.refunded_cents)}</dd>
          </dl>
          <p className="text-sm">{order.address}</p>
          {isStaff(user) ? (
            <ShipmentButtons
              orderId={order.id}
              status={order.status}
              back={back}
            />
          ) : (
            TRANSITIONS[order.status].includes("cancelled") && (
              <form action={cancelOrderAction}>
                <input
                  type="hidden"
                  name="orderId"
                  value={order.id}
                />
                <input
                  type="hidden"
                  name="back"
                  value={back}
                />
                <button className="btn btn-danger w-full">Cancel order</button>
              </form>
            )
          )}
        </aside>
      </div>
    </>
  );
}
