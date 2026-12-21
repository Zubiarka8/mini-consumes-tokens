export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

/**
 * JSON fetch against the local API; every non-2xx becomes an ApiError carrying the server's
 * message.
 */
export async function api<T>(
  path: string,
  method = "GET",
  body?: unknown,
): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      credentials: "same-origin",
      headers: { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(
      0,
      "The store server is not reachable. Is `npm run api` running?",
    );
  }
  const payload = await response
    .json()
    .catch(() => ({ error: response.statusText }));
  if (!response.ok)
    throw new ApiError(response.status, payload.error ?? "Request failed.");
  return payload as T;
}

export const formatMoney = (cents: number): string =>
  (cents / 100).toLocaleString("en-IE", { style: "currency", currency: "EUR" });
