import { Link } from "react-router";
import type { ApiError } from "../api/client";

export function Loading() {
  return (
    <p
      className="status"
      role="status"
    >
      Loading…
    </p>
  );
}

export function ErrorState({ error }: { error: ApiError }) {
  if (error.status === 403) return <Forbidden message={error.message} />;
  if (error.status === 404) return <NotFound message={error.message} />;
  return (
    <p
      className="status error"
      role="alert"
    >
      {error.message}
    </p>
  );
}

export function Empty({ children }: { children: React.ReactNode }) {
  return <p className="status empty">{children}</p>;
}

export function Forbidden({
  message = "You do not have access to this page.",
}: {
  message?: string;
}) {
  return (
    <section className="status-page">
      <h1>403 · Forbidden</h1>
      <p>{message}</p>
      <Link to="/">Back to the shop</Link>
    </section>
  );
}

export function NotFound({
  message = "We could not find that page.",
}: {
  message?: string;
}) {
  return (
    <section className="status-page">
      <h1>404 · Not found</h1>
      <p>{message}</p>
      <Link to="/">Back to the shop</Link>
    </section>
  );
}
