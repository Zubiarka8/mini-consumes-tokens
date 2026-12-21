import Notice from "../../components/Notice.tsx";
import OrderTable from "../../components/OrderTable.tsx";
import ShipmentButtons from "../../components/ShipmentButtons.tsx";
import {
  activatePolicyAction,
  createCouponAction,
  createPolicyAction,
  decideReturnAction,
  restockAction,
  toggleCouponAction,
} from "../actions.ts";
import { listCoupons, listInventory, listPolicies } from "../../lib/admin.ts";
import { getDb } from "../../lib/db.ts";
import { formatPrice } from "../../lib/money.ts";
import {
  listOrders,
  listReturns,
  STATUS_LABELS,
  type OrderStatus,
} from "../../lib/orders.ts";
import { param, requireRole, type SearchParams } from "../../lib/session.ts";

export const metadata = { title: "Admin" };
const BACK = "/admin";
const Hidden = ({ name, value }: { name: string; value: string | number }) => (
  <input
    type="hidden"
    name={name}
    value={value}
  />
);

export default async function AdminPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const user = await requireRole(["support", "manager"], "/admin");
  const manager = user.role === "manager";
  const db = getDb();
  const q = param(params, "q");
  const status =
    param(params, "status") in STATUS_LABELS ? param(params, "status") : "";
  const returns = listReturns(db);
  return (
    <>
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">Admin</h1>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      <section
        className="mb-8 flex flex-col gap-3"
        aria-labelledby="orders"
      >
        <h2
          id="orders"
          className="text-lg font-semibold"
        >
          Orders and shipments
        </h2>
        <form
          role="search"
          className="flex flex-wrap items-end gap-2"
        >
          <label className="min-w-0 flex-1">
            <span className="label">Order number or email</span>
            <input
              className="field"
              type="search"
              name="q"
              defaultValue={q}
            />
          </label>
          <label>
            <span className="label">Status</span>
            <select
              className="field"
              name="status"
              defaultValue={status}
            >
              <option value="">Any</option>
              {Object.entries(STATUS_LABELS).map(([value, label]) => (
                <option
                  key={value}
                  value={value}
                >
                  {label}
                </option>
              ))}
            </select>
          </label>
          <button className="btn">Filter</button>
        </form>
        <OrderTable
          orders={listOrders(db, { q, status })}
          showEmail
          actions={(order) => (
            <ShipmentButtons
              orderId={order.id}
              status={order.status as OrderStatus}
              back={BACK}
            />
          )}
        />
      </section>
      <section
        className="mb-8 flex flex-col gap-3"
        aria-labelledby="returns"
      >
        <h2
          id="returns"
          className="text-lg font-semibold"
        >
          Returns
        </h2>
        {returns.length === 0 ? (
          <p className="panel">No return requests.</p>
        ) : (
          <ul className="flex flex-col gap-2">
            {returns.map((item) => (
              <li
                key={item.id}
                className="panel flex flex-wrap items-center justify-between gap-2"
              >
                <span>
                  #{item.id} · order {item.order_id} · {item.items} ·{" "}
                  {formatPrice(item.refund_cents)} ·{" "}
                  <strong>{item.status}</strong>
                </span>
                {manager && item.status === "requested" && (
                  <span className="flex gap-2">
                    {["approve", "reject"].map((decision) => (
                      <form
                        key={decision}
                        action={decideReturnAction}
                      >
                        <Hidden
                          name="returnId"
                          value={item.id}
                        />
                        <Hidden
                          name="decision"
                          value={decision}
                        />
                        <Hidden
                          name="back"
                          value={BACK}
                        />
                        <button
                          className={`btn ${decision === "approve" ? "btn-primary" : "btn-danger"}`}
                        >
                          {decision === "approve" ? "Approve" : "Reject"}
                        </button>
                      </form>
                    ))}
                  </span>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>
      {manager && (
        <>
          <section
            className="mb-8 flex flex-col gap-3"
            aria-labelledby="inventory"
          >
            <h2
              id="inventory"
              className="text-lg font-semibold"
            >
              Inventory
            </h2>
            <ul className="grid grid-cols-1 gap-2 md:grid-cols-2">
              {listInventory(db).map((item) => (
                <li
                  key={item.id}
                  className="panel flex flex-wrap items-end justify-between gap-2"
                >
                  <span>
                    {item.name}{" "}
                    <span className="badge">{item.stock} in stock</span>
                  </span>
                  <form
                    action={restockAction}
                    className="flex items-end gap-2"
                  >
                    <Hidden
                      name="productId"
                      value={item.id}
                    />
                    <Hidden
                      name="back"
                      value={BACK}
                    />
                    <label className="w-24">
                      <span className="label">Units</span>
                      <input
                        className="field"
                        type="number"
                        name="quantity"
                        min={1}
                        max={1000}
                        defaultValue={5}
                      />
                    </label>
                    <button className="btn">Restock</button>
                  </form>
                </li>
              ))}
            </ul>
          </section>
          <section
            className="mb-8 flex flex-col gap-3"
            aria-labelledby="coupons"
          >
            <h2
              id="coupons"
              className="text-lg font-semibold"
            >
              Coupon rules
            </h2>
            <ul className="flex flex-col gap-2">
              {listCoupons(db).map((coupon) => (
                <li
                  key={coupon.id}
                  className="panel flex flex-wrap items-center justify-between gap-2"
                >
                  <span>
                    <strong>{coupon.code}</strong> ·{" "}
                    {coupon.kind === "percent"
                      ? `${coupon.value}%`
                      : formatPrice(coupon.value)}{" "}
                    off
                    {coupon.min_subtotal_cents
                      ? ` · min ${formatPrice(coupon.min_subtotal_cents)}`
                      : ""}
                    {coupon.members_only ? " · members" : ""}
                    {coupon.ends_at
                      ? ` · until ${coupon.ends_at.slice(0, 10)}`
                      : ""}{" "}
                    · used {coupon.uses}
                    {coupon.usage_limit ? `/${coupon.usage_limit}` : ""}
                  </span>
                  <form action={toggleCouponAction}>
                    <Hidden
                      name="couponId"
                      value={coupon.id}
                    />
                    <Hidden
                      name="active"
                      value={coupon.active ? "0" : "1"}
                    />
                    <Hidden
                      name="back"
                      value={BACK}
                    />
                    <button className="btn">
                      {coupon.active ? "Deactivate" : "Activate"}
                    </button>
                  </form>
                </li>
              ))}
            </ul>
            <form
              action={createCouponAction}
              className="panel grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4"
            >
              <Hidden
                name="back"
                value={BACK}
              />
              <label>
                <span className="label">Code</span>
                <input
                  className="field uppercase"
                  name="code"
                  required
                  pattern="[A-Za-z0-9]{3,20}"
                />
              </label>
              <label>
                <span className="label">Type</span>
                <select
                  className="field"
                  name="kind"
                >
                  <option value="percent">Percent</option>
                  <option value="fixed">Fixed (cents)</option>
                </select>
              </label>
              <label>
                <span className="label">Value</span>
                <input
                  className="field"
                  type="number"
                  name="value"
                  min={1}
                  required
                />
              </label>
              <label>
                <span className="label">Minimum subtotal (€)</span>
                <input
                  className="field"
                  type="number"
                  name="minSubtotal"
                  min={0}
                  step="0.01"
                  defaultValue={0}
                />
              </label>
              <label>
                <span className="label">Usage limit</span>
                <input
                  className="field"
                  type="number"
                  name="usageLimit"
                  min={1}
                />
              </label>
              <label>
                <span className="label">Valid until</span>
                <input
                  className="field"
                  type="date"
                  name="endsAt"
                />
              </label>
              <label className="flex min-h-11 items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  name="membersOnly"
                  className="size-5 accent-emerald-800"
                />{" "}
                Members only
              </label>
              <button className="btn btn-primary">Create coupon</button>
            </form>
          </section>
          <section
            className="flex flex-col gap-3"
            aria-labelledby="policies"
          >
            <h2
              id="policies"
              className="text-lg font-semibold"
            >
              Return policy rules
            </h2>
            <p className="text-sm text-stone-600">
              Orders keep the policy version they were placed under; changes
              apply to new orders.
            </p>
            <ul className="flex flex-col gap-2">
              {listPolicies(db).map((policy) => (
                <li
                  key={policy.id}
                  className="panel flex flex-wrap items-center justify-between gap-2"
                >
                  <span>
                    v{policy.version}: {policy.window_days}-day window,{" "}
                    {policy.restocking_fee_percent}% restocking fee{" "}
                    {policy.active ? (
                      <span className="badge">Active</span>
                    ) : null}
                  </span>
                  {!policy.active && (
                    <form action={activatePolicyAction}>
                      <Hidden
                        name="policyId"
                        value={policy.id}
                      />
                      <Hidden
                        name="back"
                        value={BACK}
                      />
                      <button className="btn">Activate</button>
                    </form>
                  )}
                </li>
              ))}
            </ul>
            <form
              action={createPolicyAction}
              className="panel flex flex-wrap items-end gap-3"
            >
              <Hidden
                name="back"
                value={BACK}
              />
              <label>
                <span className="label">Window (days)</span>
                <input
                  className="field"
                  type="number"
                  name="windowDays"
                  min={1}
                  max={365}
                  defaultValue={30}
                  required
                />
              </label>
              <label>
                <span className="label">Restocking fee (%)</span>
                <input
                  className="field"
                  type="number"
                  name="feePercent"
                  min={0}
                  max={100}
                  defaultValue={5}
                  required
                />
              </label>
              <button className="btn btn-primary">Publish new version</button>
            </form>
          </section>
        </>
      )}
    </>
  );
}
