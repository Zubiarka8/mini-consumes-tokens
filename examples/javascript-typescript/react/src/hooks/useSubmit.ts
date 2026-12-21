import { useState } from "react";
import type { ApiError } from "../api/client";

/** Wraps a form action with pending and error state so every form reports failures the same way. */
export function useSubmit<A extends unknown[]>(
  action: (...args: A) => Promise<unknown>,
) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const submit = async (...args: A) => {
    setPending(true);
    setError("");
    try {
      await action(...args);
    } catch (reason) {
      setError((reason as ApiError).message);
    } finally {
      setPending(false);
    }
  };
  return { submit, pending, error };
}
