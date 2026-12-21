export class ApiError extends Error {
  constructor(message, status, details = {}) {
    super(message);
    this.status = status;
    this.details = details ?? {};
  }
}

/**
 * Fails a form before any request: the same shape as an API validation error, so templates
 * render both alike.
 */
export function rejectIfInvalid(errors) {
  if (Object.keys(errors).length)
    throw new ApiError("Please fix the highlighted fields.", 400, errors);
}

/**
 * A `.catch` handler that pins an API failure with no field details onto one field, for the
 * listed statuses.
 */
export const onField =
  (field, ...statuses) =>
  (failure) => {
    if (
      statuses.includes(failure.status) &&
      !Object.keys(failure.details).length
    )
      failure.details = { [field]: failure.message };
    throw failure;
  };

/** JSON request against the local API; non-2xx answers throw ApiError with the server's message. */
export async function api(path, { method = "GET", body } = {}) {
  let response;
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
  if (!response.ok)
    throw new ApiError(
      payload.error ?? `Request failed (${response.status}).`,
      response.status,
      payload.details,
    );
  return payload;
}

export function queryString(params) {
  const search = new URLSearchParams(
    Object.entries(params).filter(
      ([, value]) =>
        value !== "" &&
        value !== undefined &&
        value !== null &&
        value !== false,
    ),
  );
  return search.size ? `?${search}` : "";
}
