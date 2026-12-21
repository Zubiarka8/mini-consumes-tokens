import { randomUUID } from "node:crypto";
import Link from "next/link";
import Notice from "../../components/Notice.tsx";
import {
  checkoutAction,
  emptyCartAction,
  removeFromCartAction,
  updateCartAction,
} from "../actions.ts";
import { listAddresses } from "../../lib/account.ts";
import { isMember } from "../../lib/auth.ts";
import { cartLines } from "../../lib/cart.ts";
import { getDb, one } from "../../lib/db.ts";
import { formatPrice } from "../../lib/money.ts";
import {
  FREE_SHIPPING_FROM_CENTS,
  quote,
  type Plan,
} from "../../lib/pricing.ts";
import {
  currentCartId,
  currentUser,
  param,
  type SearchParams,
} from "../../lib/session.ts";

export const metadata = { title: "Cart" };

export default async function CartPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const db = getDb();
  const user = await currentUser();
  const lines = cartLines(db, await currentCartId());
  const plan =
    user && isMember(user)
      ? (one<Plan>(db, "SELECT * FROM plans WHERE id = ?", user.plan_id) ??
        null)
      : null;
  const price = quote(
    lines.reduce((sum, line) => sum + line.price_cents * line.quantity, 0),
    plan,
  );
  const addresses = user ? listAddresses(db, user.id) : [];
  return (
    <>
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">Cart</h1>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      {lines.length === 0 ? (
        <p className="panel">
          Your cart is empty.{" "}
          <Link
            className="link"
            href="/products"
          >
            Browse the catalog
          </Link>
          .
        </p>
      ) : (
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-[2fr_1fr]">
          <section
            aria-label="Items"
            className="flex flex-col gap-3"
          >
            <ul className="flex flex-col gap-3">
              {lines.map((line) => (
                <li
                  key={line.product_id}
                  className="panel flex flex-col gap-3 sm:flex-row sm:items-
                    center sm:justify-between"
                >
                  <div>
                    <Link
                      className="link text-stone-900"
                      href={`/products/${line.slug}`}
                    >
                      {line.name}
                    </Link>
                    <p className="text-sm text-stone-600">
                      {formatPrice(line.price_cents)} each · {line.stock} in
                      stock
                    </p>
                  </div>
                  <div className="flex flex-wrap items-end gap-2">
                    <form
                      action={updateCartAction}
                      className="flex items-end gap-2"
                    >
                      <input
                        type="hidden"
                        name="productId"
                        value={line.product_id}
                      />
                      <input
                        type="hidden"
                        name="back"
                        value="/cart"
                      />
                      <label className="w-20">
                        <span className="label">Qty</span>
                        <input
                          className="field"
                          type="number"
                          name="quantity"
                          min={0}
                          max={line.stock}
                          defaultValue={line.quantity}
                          inputMode="numeric"
                        />
                      </label>
                      <button className="btn">Update</button>
                    </form>
                    <form action={removeFromCartAction}>
                      <input
                        type="hidden"
                        name="productId"
                        value={line.product_id}
                      />
                      <input
                        type="hidden"
                        name="back"
                        value="/cart"
                      />
                      <button
                        className="btn btn-danger"
                        aria-label={`Remove ${line.name}`}
                      >
                        Remove
                      </button>
                    </form>
                    <p className="min-w-20 text-right font-semibold">
                      {formatPrice(line.price_cents * line.quantity)}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
            <form action={emptyCartAction}>
              <input
                type="hidden"
                name="back"
                value="/cart"
              />
              <button className="btn btn-danger">Empty cart</button>
            </form>
          </section>
          <section
            aria-label="Checkout"
            className="panel flex h-fit flex-col gap-4"
          >
            <dl className="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm">
              <dt>Subtotal</dt>
              <dd className="text-right">{formatPrice(price.subtotal)}</dd>
              {plan && (
                <>
                  <dt>{plan.name} member discount</dt>
                  <dd className="text-right">
                    −{formatPrice(price.memberDiscount)}
                  </dd>
                </>
              )}
              <dt>Shipping</dt>
              <dd className="text-right">
                {price.shipping ? formatPrice(price.shipping) : "Free"}
              </dd>
              <dt className="font-semibold">Total before coupon</dt>
              <dd className="text-right font-semibold">
                {formatPrice(price.total)}
              </dd>
            </dl>
            {!plan && (
              <p className="text-sm text-stone-600">
                Free shipping from {formatPrice(FREE_SHIPPING_FROM_CENTS)}, or
                always as a Plus member.
              </p>
            )}
            {!user ? (
              <Link
                className="btn btn-primary"
                href="/login?next=/cart"
              >
                Sign in to check out
              </Link>
            ) : addresses.length === 0 ? (
              <Link
                className="btn btn-primary"
                href="/account"
              >
                Add a delivery address
              </Link>
            ) : (
              <form
                action={checkoutAction}
                className="flex flex-col gap-3"
              >
                <input
                  type="hidden"
                  name="back"
                  value="/cart"
                />
                <input
                  type="hidden"
                  name="idempotencyKey"
                  value={randomUUID()}
                />
                <fieldset>
                  <legend className="label">Deliver to</legend>
                  {addresses.map((address) => (
                    <label
                      key={address.id}
                      className="flex min-h-11 items-center gap-2 text-sm"
                    >
                      <input
                        type="radio"
                        name="addressId"
                        value={address.id}
                        defaultChecked={Boolean(address.is_default)}
                        className="size-5 accent-emerald-800"
                        required
                      />
                      {address.label}: {address.line1}, {address.city}
                    </label>
                  ))}
                </fieldset>
                <label>
                  <span className="label">Coupon (optional)</span>
                  <input
                    className="field uppercase"
                    name="coupon"
                    autoComplete="off"
                  />
                </label>
                <label>
                  <span className="label">Card number (simulated)</span>
                  <input
                    className="field"
                    name="card"
                    inputMode="numeric"
                    autoComplete="off"
                    required
                    defaultValue="4242 4242 4242 4242"
                    aria-describedby="card-help"
                  />
                </label>
                <p
                  id="card-help"
                  className="text-xs text-stone-600"
                >
                  Any 12–19 digits work; a number ending in 0002 is declined.
                </p>
                <button className="btn btn-primary">Place order</button>
              </form>
            )}
          </section>
        </div>
      )}
    </>
  );
}
