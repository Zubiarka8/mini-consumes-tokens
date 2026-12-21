import { useState } from "react";
import { Link, useNavigate } from "react-router";
import { api } from "../api/client";
import { QuoteTable } from "../components/QuoteTable";
import { Empty, ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import { useSession } from "../hooks/useSession";
import { useSubmit } from "../hooks/useSubmit";
import type { Address, Cart, Order } from "../types";

export function Checkout() {
  const [coupon, setCoupon] = useState("");
  const cart = useApi<Cart>(`/cart?coupon=${encodeURIComponent(coupon)}`);
  const addresses = useApi<Address[]>("/addresses");
  const { refresh } = useSession();
  const navigate = useNavigate();
  // One key per rendered form: a double click or retry returns the first order instead of
  // charging twice.
  const [idempotencyKey] = useState(() => crypto.randomUUID());
  const { submit, pending, error } = useSubmit(async (form: FormData) => {
    const { order } = await api<{ order: Order }>("/checkout", "POST", {
      addressId: Number(form.get("addressId")),
      cardNumber: form.get("cardNumber"),
      couponCode: coupon,
      idempotencyKey,
    });
    await refresh();
    navigate(`/orders/${order.number}`, { state: { placed: true } });
  });
  if (cart.error || addresses.error)
    return <ErrorState error={(cart.error ?? addresses.error)!} />;
  if (!cart.data || !addresses.data) return <Loading />;
  if (!cart.data.lines.length)
    return (
      <Empty>
        Your cart is empty. <Link to="/">Browse the catalog</Link>
      </Empty>
    );
  if (!addresses.data.length)
    return (
      <Empty>
        Add a shipping address first.{" "}
        <Link to="/account">Manage addresses</Link>
      </Empty>
    );
  return (
    <section className="narrow mx-auto">
      <h1>Checkout</h1>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          setCoupon(
            String(
              new FormData(event.currentTarget).get("coupon") ?? "",
            ).trim(),
          );
        }}
      >
        <label className="form-label d-block">
          Coupon{" "}
          <input
            className="form-control"
            name="coupon"
            defaultValue={coupon}
            placeholder="WELCOME10"
          />
        </label>
        <button
          type="submit"
          className="btn btn-outline-primary"
        >
          Apply
        </button>
        {cart.data.couponError && (
          <p
            role="alert"
            className="text-danger"
          >
            {cart.data.couponError}
          </p>
        )}
      </form>
      <QuoteTable quote={cart.data.quote} />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit(new FormData(event.currentTarget));
        }}
      >
        <fieldset>
          <legend>Ship to</legend>
          {addresses.data.map((address) => (
            <label
              key={address.id}
              className="form-check"
            >
              <input
                className="form-check-input"
                type="radio"
                name="addressId"
                value={address.id}
                defaultChecked={Boolean(address.is_default)}
                required
              />
              {address.label}: {address.line1}, {address.city}
            </label>
          ))}
        </fieldset>
        <label className="form-label d-block">
          Card number (simulated){" "}
          <input
            className="form-control"
            name="cardNumber"
            inputMode="numeric"
            required
            defaultValue="4242 4242 4242 4242"
          />
        </label>
        {error && (
          <p
            role="alert"
            className="text-danger"
          >
            {error}
          </p>
        )}
        <button
          className="btn btn-primary"
          type="submit"
          disabled={pending}
        >
          {pending ? "Placing order…" : "Place order"}
        </button>
      </form>
    </section>
  );
}
