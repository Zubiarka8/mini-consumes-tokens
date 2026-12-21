import Notice from "../../components/Notice.tsx";
import {
  addAddressAction,
  joinMembershipAction,
  setDefaultAddressAction,
  updateProfileAction,
} from "../actions.ts";
import { listAddresses, listPlans } from "../../lib/account.ts";
import { isMember } from "../../lib/auth.ts";
import { getDb } from "../../lib/db.ts";
import { formatPrice } from "../../lib/money.ts";
import { param, requireUser, type SearchParams } from "../../lib/session.ts";

export const metadata = { title: "Account" };

export default async function AccountPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const user = await requireUser("/account");
  const db = getDb();
  const plans = listPlans(db);
  const plan = plans.find((item) => item.id === user.plan_id);
  return (
    <>
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">Account</h1>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <section
          className="panel flex flex-col gap-3"
          aria-labelledby="profile"
        >
          <h2
            id="profile"
            className="text-lg font-semibold"
          >
            Profile
          </h2>
          <p className="text-sm text-stone-600">
            {user.email} · {user.role}
          </p>
          <form
            action={updateProfileAction}
            className="flex flex-wrap items-end gap-2"
          >
            <input
              type="hidden"
              name="back"
              value="/account"
            />
            <label className="min-w-0 flex-1">
              <span className="label">Name</span>
              <input
                className="field"
                name="name"
                defaultValue={user.name}
                required
              />
            </label>
            <button className="btn">Save</button>
          </form>
        </section>
        <section
          className="panel flex flex-col gap-3"
          aria-labelledby="membership"
        >
          <h2
            id="membership"
            className="text-lg font-semibold"
          >
            Membership
          </h2>
          {isMember(user) && plan ? (
            <p>
              {plan.name} member until {user.member_until!.slice(0, 10)}:{" "}
              {plan.discount_percent}% off
              {plan.free_shipping ? " and free shipping" : ""}.
            </p>
          ) : (
            <form
              action={joinMembershipAction}
              className="flex flex-col gap-3"
            >
              <input
                type="hidden"
                name="back"
                value="/account"
              />
              <fieldset className="flex flex-col gap-1">
                <legend className="label">Plan</legend>
                {plans.map((item) => (
                  <label
                    key={item.id}
                    className="flex min-h-11 items-center gap-2 text-sm"
                  >
                    <input
                      type="radio"
                      name="plan"
                      value={item.slug}
                      required
                      className="size-5 accent-emerald-800"
                    />
                    {item.name}: {formatPrice(item.price_cents)}/year,{" "}
                    {item.discount_percent}% off
                    {item.free_shipping ? ", free shipping" : ""}, members-only
                    products
                  </label>
                ))}
              </fieldset>
              <label>
                <span className="label">Card number (simulated)</span>
                <input
                  className="field"
                  name="card"
                  inputMode="numeric"
                  defaultValue="4242 4242 4242 4242"
                  required
                />
              </label>
              <button className="btn btn-primary">Join</button>
            </form>
          )}
        </section>
        <section
          className="panel flex flex-col gap-3 lg:col-span-2"
          aria-labelledby="addresses"
        >
          <h2
            id="addresses"
            className="text-lg font-semibold"
          >
            Addresses
          </h2>
          <ul className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {listAddresses(db, user.id).map((address) => (
              <li
                key={address.id}
                className="flex flex-wrap items-center justify-between gap-2
                  rounded-md border border-stone-200 p-3"
              >
                <span>
                  {address.label}: {address.line1}, {address.postal_code}{" "}
                  {address.city}
                </span>
                {address.is_default ? (
                  <span className="badge">Default</span>
                ) : (
                  <form action={setDefaultAddressAction}>
                    <input
                      type="hidden"
                      name="back"
                      value="/account"
                    />
                    <input
                      type="hidden"
                      name="addressId"
                      value={address.id}
                    />
                    <button className="btn">Make default</button>
                  </form>
                )}
              </li>
            ))}
          </ul>
          <form
            action={addAddressAction}
            className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4"
          >
            <input
              type="hidden"
              name="back"
              value="/account"
            />
            <label>
              <span className="label">Label</span>
              <input
                className="field"
                name="label"
                placeholder="Home"
                required
              />
            </label>
            <label>
              <span className="label">Street</span>
              <input
                className="field"
                name="line1"
                autoComplete="address-line1"
                required
              />
            </label>
            <label>
              <span className="label">City</span>
              <input
                className="field"
                name="city"
                autoComplete="address-level2"
                required
              />
            </label>
            <label>
              <span className="label">Postal code</span>
              <input
                className="field"
                name="postal_code"
                autoComplete="postal-code"
                required
              />
            </label>
            <label className="flex min-h-11 items-center gap-2 text-sm">
              <input
                type="checkbox"
                name="default"
                className="size-5 accent-emerald-800"
              />{" "}
              Make default
            </label>
            <button className="btn btn-primary sm:col-start-2 lg:col-start-4">
              Add address
            </button>
          </form>
        </section>
      </div>
    </>
  );
}
