import Link from "next/link";
import Notice from "../../components/Notice.tsx";
import { loginAction } from "../actions.ts";
import { param, type SearchParams } from "../../lib/session.ts";

export const metadata = { title: "Sign in" };

export default async function LoginPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const params = await searchParams;
  const next = param(params, "next") || "/account";
  return (
    <div className="mx-auto max-w-md">
      <h1 className="mb-4 text-2xl font-semibold tracking-tight">Sign in</h1>
      <Notice
        notice={param(params, "notice")}
        error={param(params, "error")}
      />
      <form
        action={loginAction}
        className="panel flex flex-col gap-4"
      >
        <input
          type="hidden"
          name="next"
          value={next}
        />
        <input
          type="hidden"
          name="back"
          value={`/login?next=${encodeURIComponent(next)}`}
        />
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
          <span className="label">Password</span>
          <input
            className="field"
            type="password"
            name="password"
            autoComplete="current-password"
            required
          />
        </label>
        <button className="btn btn-primary">Sign in</button>
        <p className="text-sm">
          New here?{" "}
          <Link
            className="link"
            href="/register"
          >
            Create an account
          </Link>
          . Items in your cart are kept.
        </p>
      </form>
    </div>
  );
}
