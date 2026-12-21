import { formatMoney, api } from "../api/client";
import { ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import { useSession } from "../hooks/useSession";
import { useSubmit } from "../hooks/useSubmit";
import type { Plan } from "../types";
import { Link } from "react-router";

export function Membership() {
  const plans = useApi<Plan[]>("/plans");
  const { user, membership, refresh } = useSession();
  const { submit, pending, error } = useSubmit(async (plan: string) => {
    await api("/membership", "POST", {
      plan,
      cardNumber: "4242 4242 4242 4242",
    });
    await refresh();
  });
  if (plans.error) return <ErrorState error={plans.error} />;
  if (!plans.data) return <Loading />;
  return (
    <section>
      <h1>Membership</h1>
      {membership && (
        <p
          className="text-success"
          role="status"
        >
          You are a {membership.name} member until{" "}
          {membership.expires_at.slice(0, 10)}.
        </p>
      )}
      <div className="grid">
        {plans.data.map((plan) => (
          <article
            key={plan.code}
            className="card card-body h-100"
          >
            <h2>{plan.name}</h2>
            <p className="price">{formatMoney(plan.fee_cents)} / month</p>
            <p>
              {plan.discount_percent}% off every order
              {plan.free_shipping ? ", free shipping" : ""}, members-only
              products and coupons.
            </p>
            {!user ? (
              <Link to="/login?next=/membership">Log in to join</Link>
            ) : (
              !membership && (
                <button
                  className="btn btn-primary"
                  type="button"
                  disabled={pending}
                  onClick={() => submit(plan.code)}
                >
                  Join with test card
                </button>
              )
            )}
          </article>
        ))}
      </div>
      {error && (
        <p
          role="alert"
          className="text-danger"
        >
          {error}
        </p>
      )}
    </section>
  );
}
