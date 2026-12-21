// Field rules shared by the pages (#shared/validation) and server/lib (relative
// import), so the browser and the
// server reject the same input with the same messages. Each validator returns {
// field: message } for failing fields.

export type FieldErrors = Record<string, string>;

// Local demo policy (examples/store.md): 8 to 64 ASCII digits, kept as a string
// so leading zeros survive.
export const PASSWORD_MIN = 8;
export const PASSWORD_MAX = 64;
export const NAME_MAX = 80;
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const DIGITS = /^[0-9]+$/;

const text = (value: unknown): string =>
  typeof value === "string" ? value : "";

function collect(checks: FieldErrors): FieldErrors {
  return Object.fromEntries(
    Object.entries(checks).filter(([, message]) => message),
  );
}

export function emailError(value: unknown): string {
  const email = text(value).trim();
  if (!email) return "Enter your email address.";
  if (email.length > 254 || !EMAIL.test(email))
    return "Enter a valid email address, like name@example.test.";
  return "";
}

export function passwordError(value: unknown): string {
  const password = text(value);
  if (!password) return "Enter a password.";
  if (!DIGITS.test(password))
    return "Use digits 0-9 only (8 to 64); letters, spaces and symbols are not allowed.";
  if (password.length < PASSWORD_MIN)
    return `Use at least ${PASSWORD_MIN} digits (0-9).`;
  if (password.length > PASSWORD_MAX)
    return `Use at most ${PASSWORD_MAX} digits (0-9).`;
  return "";
}

export function nameError(value: unknown): string {
  const name = text(value).trim();
  if (!name) return "Enter your name.";
  if (name.length > NAME_MAX)
    return `Keep your name under ${NAME_MAX} characters.`;
  return "";
}

export const validateLogin = (input: {
  email?: unknown;
  password?: unknown;
}): FieldErrors =>
  collect({
    email: emailError(input.email),
    password: passwordError(input.password),
  });

export function validateRegistration(input: {
  name?: unknown;
  email?: unknown;
  password?: unknown;
  password_confirm?: unknown;
}): FieldErrors {
  const confirmMismatch =
    input.password_confirm !== undefined &&
    input.password_confirm !== input.password;
  return collect({
    name: nameError(input.name),
    email: emailError(input.email),
    password: passwordError(input.password),
    password_confirm: confirmMismatch
      ? "The password confirmation does not match."
      : "",
  });
}

const ADDRESS_LABELS: Record<string, string> = {
  line1: "street",
  city: "city",
  postal_code: "postal code",
  country: "country",
};

export function validateAddress(input: Record<string, unknown>): FieldErrors {
  const errors: FieldErrors = {};
  for (const [field, label] of Object.entries(ADDRESS_LABELS)) {
    const value = text(input[field]).trim();
    if (!value) errors[field] = `Fill in the ${label}.`;
    else if (value.length > 100)
      errors[field] = `Keep the ${label} under 100 characters.`;
  }
  if (
    !errors.postal_code &&
    !/^[A-Za-z0-9][A-Za-z0-9 -]{1,9}$/.test(text(input.postal_code).trim())
  ) {
    errors.postal_code = "Use 2 to 10 letters, digits, spaces or hyphens.";
  }
  if (!errors.country && !/^[A-Z]{2}$/.test(text(input.country).trim()))
    errors.country = "Use the two-letter country code in capitals, like ES.";
  return errors;
}

/** A whole number sent as a JSON integer or a digit string; anything else (1.5,
 * "", true, "1e2", "-1") is NaN.
 */
export function wholeNumber(value: unknown): number {
  if (Number.isInteger(value)) return value as number;
  return typeof value === "string" && /^\d{1,9}$/.test(value.trim())
    ? Number(value.trim())
    : Number.NaN;
}

export function quantityError(
  value: unknown,
  { min = 1, max = 999 } = {},
): string {
  if (value === "" || value === null || value === undefined)
    return "Enter a quantity.";
  const amount = wholeNumber(value);
  if (Number.isNaN(amount)) return "Quantity must be a whole number, like 2.";
  if (amount < min)
    return `Quantity must be a whole number of at least ${min}.`;
  if (amount > max) return `Quantity must be at most ${max}.`;
  return "";
}

// Simulated gateway: 12 to 19 digits, spaces or hyphens allowed between groups.
export function cardError(value: unknown): string {
  const digits = text(value).replace(/[\s-]/g, "");
  if (!digits) return "Enter your card number.";
  if (!/^\d{12,19}$/.test(digits))
    return "Enter a card number of 12 to 19 digits.";
  return "";
}

/** An empty code means "no coupon"; anything else must look like a code before
 * the database is asked.
 */
export function couponCodeError(value: unknown): string {
  const code = text(value).trim();
  return code.length > 32 || (code && !/^[A-Za-z0-9-]+$/.test(code))
    ? "Coupon codes are up to 32 letters, digits or hyphens."
    : "";
}

export const RESTOCK_MAX = 1000;

export const validateRestock = (input: {
  productId?: unknown;
  quantity?: unknown;
}): FieldErrors =>
  collect({
    productId: wholeNumber(input.productId) > 0 ? "" : "Choose a product.",
    quantity: quantityError(input.quantity, { max: RESTOCK_MAX })
      ? `Restock quantity must be a whole number from 1 to ${RESTOCK_MAX}.`
      : "",
  });

const isDate = (value: unknown) =>
  /^\d{4}-\d{2}-\d{2}/.test(text(value)) &&
  !Number.isNaN(new Date(text(value)).getTime());
const blank = (value: unknown) =>
  value === "" || value === null || value === undefined;

export function validateCoupon(input: Record<string, unknown>): FieldErrors {
  const kind = input.kind;
  const value = wholeNumber(input.value);
  const minimum = blank(input.min_subtotal_cents)
    ? 0
    : wholeNumber(input.min_subtotal_cents);
  const limit = blank(input.usage_limit)
    ? null
    : wholeNumber(input.usage_limit);
  return collect({
    code: /^[A-Za-z0-9]{3,20}$/.test(text(input.code).trim())
      ? ""
      : "Use 3 to 20 letters or digits for the code.",
    kind:
      kind === "percent" || kind === "fixed" ? "" : "Choose percent or fixed.",
    value:
      value > 0 && !(kind === "percent" && value > 100)
        ? ""
        : "Enter a positive whole value (percent at most 100).",
    min_subtotal_cents:
      minimum >= 0 ? "" : "Minimum subtotal must be zero or more whole cents.",
    usage_limit:
      limit === null || limit > 0
        ? ""
        : "Usage limit must be a positive whole number.",
    members_only:
      blank(input.members_only) || typeof input.members_only === "boolean"
        ? ""
        : "Choose yes or no.",
    valid_from: isDate(input.valid_from) ? "" : "Enter a start date.",
    valid_until: !isDate(input.valid_until)
      ? "Enter an end date."
      : isDate(input.valid_from) &&
          new Date(text(input.valid_until)) <= new Date(text(input.valid_from))
        ? "The validity window must end after it starts."
        : "",
  });
}

export function validatePolicy(input: Record<string, unknown>): FieldErrors {
  const windowDays = wholeNumber(input.window_days);
  const fee = wholeNumber(input.restocking_fee_percent);
  const summary = text(input.summary).trim();
  return collect({
    window_days:
      windowDays >= 0 && windowDays <= 365
        ? ""
        : "Window must be 0 to 365 days.",
    restocking_fee_percent:
      fee >= 0 && fee <= 100 ? "" : "Restocking fee must be 0 to 100 percent.",
    summary: !summary
      ? "Describe the policy for customers."
      : summary.length > 300
        ? "Keep the summary under 300 characters."
        : "",
    activate:
      blank(input.activate) || typeof input.activate === "boolean"
        ? ""
        : "Choose yes or no.",
  });
}

export const REASON_MAX = 500;

/**
 * Return request: `items` are { lineId, quantity } pairs; `lines` are the order
 * lines still returnable.
 * Errors are keyed `line-<id>` and `reason`; "nothing chosen" lands on the first line.
 */
export function validateReturn(
  input: { items?: unknown; reason?: unknown },
  lines: { id: number; name: string; quantity: number; returned: number }[],
): FieldErrors {
  const errors: FieldErrors = {};
  const items = Array.isArray(input.items)
    ? (input.items as { lineId?: unknown; quantity?: unknown }[])
    : [];
  let chosen = 0;
  for (const item of items) {
    const line = lines.find(
      (candidate) => candidate.id === wholeNumber(item?.lineId),
    );
    if (!line) {
      errors.items = "Choose items from this order.";
      continue;
    }
    if (blank(item.quantity)) continue;
    const left = line.quantity - line.returned;
    const amount = wholeNumber(item.quantity);
    if (Number.isNaN(amount))
      errors[`line-${line.id}`] = "Quantity must be a whole number, like 2.";
    else if (amount > left)
      errors[`line-${line.id}`] =
        `You can return at most ${left} of ${line.name}.`;
    else if (amount > 0) chosen += 1;
  }
  if (!chosen && !Object.keys(errors).length)
    errors[lines[0] ? `line-${lines[0].id}` : "items"] =
      "Choose at least one item to return.";
  const reason = text(input.reason).trim();
  if (!reason) errors.reason = "Tell us why you are returning the items.";
  else if (reason.length > REASON_MAX)
    errors.reason = `Keep the reason under ${REASON_MAX} characters.`;
  return errors;
}
