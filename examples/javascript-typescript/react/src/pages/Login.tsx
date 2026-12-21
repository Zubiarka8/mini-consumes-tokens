import { useState } from "react";
import { useNavigate, useSearchParams } from "react-router";
import { api } from "../api/client";
import { useSession } from "../hooks/useSession";
import { useSubmit } from "../hooks/useSubmit";
import type { Session } from "../types";

export function Login() {
  const [mode, setMode] = useState<"login" | "register">("login");
  const [params] = useSearchParams();
  const { replace } = useSession();
  const navigate = useNavigate();
  const next = params.get("next")?.startsWith("/") ? params.get("next")! : "/";
  const { submit, pending, error } = useSubmit(async (form: FormData) => {
    replace(await api<Session>(`/${mode}`, "POST", Object.fromEntries(form)));
    navigate(next, { replace: true });
  });
  return (
    <section className="narrow mx-auto">
      <h1>{mode === "login" ? "Log in" : "Create an account"}</h1>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit(new FormData(event.currentTarget));
        }}
      >
        {mode === "register" && (
          <label className="form-label d-block">
            Name{" "}
            <input
              className="form-control"
              name="name"
              required
              autoComplete="name"
            />
          </label>
        )}
        <label className="form-label d-block">
          Email{" "}
          <input
            className="form-control"
            name="email"
            type="email"
            required
            autoComplete="email"
          />
        </label>
        <label className="form-label d-block">
          Password{" "}
          <input
            className="form-control"
            name="password"
            type="password"
            required
            minLength={mode === "register" ? 8 : undefined}
            autoComplete={
              mode === "login" ? "current-password" : "new-password"
            }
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
          {mode === "login" ? "Log in" : "Register"}
        </button>
      </form>
      <button
        type="button"
        className="btn btn-link"
        onClick={() => setMode(mode === "login" ? "register" : "login")}
      >
        {mode === "login"
          ? "New here? Create an account"
          : "Have an account? Log in"}
      </button>
    </section>
  );
}
