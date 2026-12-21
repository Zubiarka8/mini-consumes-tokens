import { Injectable } from "@angular/core";

export type FieldErrors = Record<string, string>;

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
    public details: FieldErrors = {},
  ) {
    super(message);
  }
}

/** Fails a form before any request, in the same shape as an API validation error. */
export function rejectIfInvalid(errors: object): void {
  if (Object.keys(errors).length) {
    throw new ApiError(
      "Please fix the highlighted fields.",
      400,
      errors as FieldErrors,
    );
  }
}

/** Pins an API failure with no field details onto one field, for the listed statuses. */
export const onField =
  (field: string, ...statuses: number[]) =>
  (failure: ApiError): never => {
    if (
      statuses.includes(failure.status) &&
      !Object.keys(failure.details).length
    ) {
      failure.details = { [field]: failure.message };
    }
    throw failure;
  };

export function queryString(params: Record<string, unknown>): string {
  const search = new URLSearchParams(
    Object.entries(params)
      .filter(
        ([, value]) =>
          value !== "" &&
          value !== undefined &&
          value !== null &&
          value !== false,
      )
      .map(([key, value]) => [key, String(value)]),
  );
  return search.size ? `?${search}` : "";
}

interface RequestOptions {
  method?: string;
  body?: unknown;
}

/** JSON requests against the local API; non-2xx answers throw an ApiError with the server's message. */
@Injectable({ providedIn: "root" })
export class ApiService {
  async request<T = any>(
    path: string,
    { method = "GET", body }: RequestOptions = {},
  ): Promise<T> {
    let response: Response;
    try {
      response = await fetch(`/api${path}`, {
        method,
        headers: {
          "Content-Type": "application/json",
          Accept: "application/json",
        },
        body: body === undefined ? undefined : JSON.stringify(body),
      });
    } catch {
      throw new ApiError(
        "Cannot reach the store. Check your connection and try again.",
        0,
      );
    }
    const payload = await response.json().catch(() => ({}));
    if (!response.ok) {
      throw new ApiError(
        payload.error ?? `Request failed (${response.status}).`,
        response.status,
        payload.details ?? {},
      );
    }
    return payload;
  }
}
