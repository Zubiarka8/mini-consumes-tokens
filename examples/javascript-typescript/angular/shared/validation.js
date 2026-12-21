// Field rules shared by the Angular forms and the API, so the browser and the server reject the
// same input
// with the same messages. Each validator returns { field: message } for the fields that fail.

// Local demo policy (store.md): passwords are 8 to 64 ASCII digits, kept as a string so leading
// zeros survive.
export const PASSWORD_MIN = 8;
export const PASSWORD_MAX = 64;
export const NAME_MAX = 80;
export const EMAIL_MAX = 254;
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const DIGITS = /^[0-9]+$/;

const text = (value) => (typeof value === "string" ? value : "");

export function emailError(value) {
  const email = text(value).trim();
  if (!email) return "Enter your email address.";
  if (email.length > EMAIL_MAX) return `Use at most ${EMAIL_MAX} characters.`;
  if (!EMAIL_PATTERN.test(email))
    return "Enter an email address like name@example.com.";
  return "";
}

export function passwordError(value) {
  const password = text(value);
  if (!password) return "Enter your password.";
  if (!DIGITS.test(password))
    return "Use digits 0-9 only, with no letters, spaces or symbols.";
  if (password.length < PASSWORD_MIN)
    return `Use at least ${PASSWORD_MIN} digits.`;
  if (password.length > PASSWORD_MAX)
    return `Use at most ${PASSWORD_MAX} digits.`;
  return "";
}

export function nameError(value) {
  const name = text(value).trim();
  if (!name) return "Enter your name.";
  if (name.length > NAME_MAX) return `Use at most ${NAME_MAX} characters.`;
  return "";
}

function collect(checks) {
  return Object.fromEntries(
    Object.entries(checks).filter(([, message]) => message),
  );
}

export const validateLogin = ({ email, password } = {}) =>
  collect({ email: emailError(email), password: passwordError(password) });

export const validateRegistration = ({ name, email, password } = {}) =>
  collect({
    name: nameError(name),
    email: emailError(email),
    password: passwordError(password),
  });

export const ADDRESS_FIELDS = [
  "label",
  "full_name",
  "line1",
  "city",
  "postal_code",
  "country",
];
const ADDRESS_MAX = 100;
const POSTAL_PATTERN = /^[A-Za-z0-9][A-Za-z0-9 -]{1,9}$/;
const COUNTRY_PATTERN = /^[A-Z]{2}$/;

/**
 * Shipping address: every field required and bounded; a postal code shape and a two-letter
 * country code.
 */
export function validateAddress(input = {}) {
  const errors = {};
  for (const field of ADDRESS_FIELDS) {
    const value = text(input[field]).trim();
    if (!value) errors[field] = "Required.";
    else if (value.length > ADDRESS_MAX)
      errors[field] = `Use at most ${ADDRESS_MAX} characters.`;
  }
  const postal = text(input.postal_code).trim();
  if (!errors.postal_code && !POSTAL_PATTERN.test(postal))
    errors.postal_code = "Use 2 to 10 letters, digits, spaces or hyphens.";
  const country = text(input.country).trim();
  if (!errors.country && !COUNTRY_PATTERN.test(country))
    errors.country = "Use the two-letter country code in capitals, like ES.";
  return errors;
}

/**
 * A whole number sent as a JSON integer or a digit string; anything else (1.5, "", true, "1e2")
 * is NaN.
 */
export function wholeNumber(value) {
  if (Number.isInteger(value)) return value;
  return typeof value === "string" && /^\d{1,9}$/.test(value.trim())
    ? Number(value.trim())
    : NaN;
}

export function quantityError(value, { min = 1, max = 999 } = {}) {
  if (value === "" || value === null || value === undefined)
    return "Enter a quantity.";
  const amount = wholeNumber(value);
  if (Number.isNaN(amount))
    return /^\s*-\d+\s*$/.test(String(value))
      ? `Enter at least ${min}.`
      : "Enter a whole number, like 2.";
  if (amount < min) return `Enter at least ${min}.`;
  if (amount > max) return `Enter at most ${max}.`;
  return "";
}

export const RESTOCK_MAX = 1000;
const SLUG_PATTERN = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;

export function slugError(value) {
  const slug = text(value).trim();
  if (!slug) return "Enter a product slug.";
  if (slug.length > 80 || !SLUG_PATTERN.test(slug))
    return "Use the product slug: lowercase letters, digits and single hyphens, like enamel-mug.";
  return "";
}

export const validateRestock = ({ slug, quantity } = {}) =>
  collect({
    slug: slugError(slug),
    quantity: quantityError(quantity, { max: RESTOCK_MAX }),
  });

// Simulated gateway (store.md): 16 digits, spaces allowed between groups.
export function cardNumberError(value) {
  const digits = text(value).replace(/\s+/g, "");
  if (!digits) return "Enter your card number.";
  if (!/^\d{16}$/.test(digits))
    return "Enter the 16 digits of the card; spaces are allowed.";
  return "";
}

export const COUPON_MAX = 32;

/**
 * An empty code means "no coupon"; anything else must look like a code before the database is
 * asked.
 */
export function couponError(value) {
  const code = text(value).trim();
  if (code.length > COUPON_MAX || (code && !/^[A-Za-z0-9-]+$/.test(code)))
    return `Coupon codes are up to ${COUPON_MAX} letters, digits or hyphens.`;
  return "";
}

export const SHIPMENT_STATUSES = [
  "pending",
  "packed",
  "in_transit",
  "delivered",
  "cancelled",
];
export const SEARCH_MAX = 100;

export const validateOrderFilter = ({ q = "", status = "" } = {}) =>
  collect({
    q:
      text(q).trim().length > SEARCH_MAX
        ? `Use at most ${SEARCH_MAX} characters.`
        : "",
    status:
      status && !SHIPMENT_STATUSES.includes(status)
        ? "Choose a shipment status from the list."
        : "",
  });

export const REASON_MAX = 500;

/**
 * Return request: `quantities` maps order item id to the wanted count; `items` are the order lines.
 * Errors are keyed `reason` and `item-<id>`; "nothing chosen" lands on the first item.
 */
export function validateReturn({ reason, quantities = {} } = {}, items = []) {
  const errors = {};
  const why = text(reason).trim();
  if (!why) errors.reason = "Tell us why you are returning these items.";
  else if (why.length > REASON_MAX)
    errors.reason = `Use at most ${REASON_MAX} characters.`;
  let chosen = 0;
  for (const item of items) {
    const raw = quantities[item.id];
    if (raw === undefined || raw === null || raw === "") continue;
    const left = item.quantity - item.returned_quantity;
    const message = quantityError(raw, { min: 0, max: left });
    if (message)
      errors[`item-${item.id}`] = message.startsWith("Enter at most")
        ? `You can return at most ${left} of ${item.name}.`
        : message;
    else if (wholeNumber(raw) > 0) chosen += 1;
  }
  if (
    !chosen &&
    items.length &&
    !Object.keys(errors).some((key) => key.startsWith("item-"))
  ) {
    errors[`item-${items[0].id}`] = "Choose at least one item to return.";
  }
  return errors;
}
