import Notice from "../../components/Notice.tsx";
import { registerAction } from "../actions.ts";
import { param, type SearchParams } from "../../lib/session.ts";

export const metadata = { title: "Create account" };

export default async function RegisterPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  return (
    <div className="mx-auto max-w-md">
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">
        Create account
      </h1>
      <Notice error={param(params, "error")} />
      <form
        action={registerAction}
        className="panel flex flex-col gap-4"
      >
        <input
          type="hidden"
          name="back"
          value="/register"
        />
        <label>
          <span className="label">Name</span>
          <input
            className="field"
            name="name"
            autoComplete="name"
            required
          />
        </label>
        <label>
          <span className="label">Email</span>
          <input
            className="field"
            type="email"
            name="email"
            autoComplete="email"
            required
          />
        </label>
        <label>
          <span className="label">Password (8+ characters)</span>
          <input
            className="field"
            type="password"
            name="password"
            minLength={8}
            autoComplete="new-password"
            required
          />
        </label>
        <button className="btn btn-primary">Create account</button>
      </form>
    </div>
  );
}
