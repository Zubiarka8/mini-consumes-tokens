import { api } from "../api/client";
import { ErrorState, Loading } from "../components/Status";
import { useApi } from "../hooks/useApi";
import { useSession } from "../hooks/useSession";
import { useSubmit } from "../hooks/useSubmit";
import type { Address } from "../types";

export function Account() {
  const { user, membership } = useSession();
  const addresses = useApi<Address[]>("/addresses");
  const save = useSubmit(async (form: HTMLFormElement) => {
    addresses.setData(
      await api<Address[]>("/addresses", "POST", {
        ...Object.fromEntries(new FormData(form)),
        isDefault: new FormData(form).has("isDefault"),
      }),
    );
    form.reset();
  });
  const makeDefault = useSubmit(async (id: number) =>
    addresses.setData(
      await api<Address[]>(`/addresses/${id}/default`, "PUT", {}),
    ),
  );
  if (addresses.error) return <ErrorState error={addresses.error} />;
  if (!addresses.data) return <Loading />;
  return (
    <section className="narrow mx-auto">
      <h1>{user?.name}</h1>
      <p className="text-body-secondary">
        {user?.email} · {user?.role}
        {membership && ` · ${membership.name} member`}
      </p>
      <h2>Addresses</h2>
      <ul>
        {addresses.data.map((address) => (
          <li key={address.id}>
            {address.label}: {address.full_name}, {address.line1},{" "}
            {address.postal_code} {address.city} {address.country}
            {address.is_default ? (
              <strong> (default)</strong>
            ) : (
              <button
                type="button"
                className="btn btn-link"
                onClick={() => makeDefault.submit(address.id)}
              >
                Make default
              </button>
            )}
          </li>
        ))}
      </ul>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          save.submit(event.currentTarget);
        }}
      >
        <label className="form-label d-block">
          Label{" "}
          <input
            className="form-control"
            name="label"
            required
          />
        </label>
        <label className="form-label d-block">
          Full name{" "}
          <input
            className="form-control"
            name="fullName"
            required
          />
        </label>
        <label className="form-label d-block">
          Street{" "}
          <input
            className="form-control"
            name="line1"
            required
          />
        </label>
        <label className="form-label d-block">
          City{" "}
          <input
            className="form-control"
            name="city"
            required
          />
        </label>
        <label className="form-label d-block">
          Postal code{" "}
          <input
            className="form-control"
            name="postalCode"
            required
          />
        </label>
        <label className="form-label d-block">
          Country{" "}
          <input
            className="form-control"
            name="country"
            required
            maxLength={2}
            defaultValue="ES"
          />
        </label>
        <label className="form-check">
          <input
            className="form-check-input"
            type="checkbox"
            name="isDefault"
          />{" "}
          Make default
        </label>
        {(save.error || makeDefault.error) && (
          <p
            role="alert"
            className="text-danger"
          >
            {save.error || makeDefault.error}
          </p>
        )}
        <button
          className="btn btn-primary"
          type="submit"
          disabled={save.pending}
        >
          Add address
        </button>
      </form>
    </section>
  );
}
