// Browser-side form rules: the same validators the server runs (served from /shared), so both
// sides reject the same input with the same messages. Without JavaScript the server renders the
// errors instead.
import {
  cardNumberError,
  nameError,
  validateAddress,
  validateLogin,
  validateRegistration,
  validateRestock,
} from "/shared/validation.js";

const RULES = {
  login: validateLogin,
  register: validateRegistration,
  profile: ({ name }) => collect({ name: nameError(name) }),
  address: validateAddress,
  restock: validateRestock,
  card: ({ card_number }) =>
    collect({ card_number: cardNumberError(card_number) }),
  checkout: ({ card_number, address_id }) =>
    collect({
      card_number: cardNumberError(card_number),
      address_id: address_id ? "" : "Choose a shipping address.",
    }),
};
const SUMMARY = "Please fix the highlighted fields.";

function collect(checks) {
  return Object.fromEntries(
    Object.entries(checks).filter(([, message]) => message),
  );
}

function fields(form) {
  return Object.fromEntries(new FormData(form).entries());
}

function setError(form, name, message) {
  const slot = form.querySelector(`[data-error-for="${name}"]`);
  const inputs = form.querySelectorAll(`[name="${name}"]`);
  if (slot) {
    slot.textContent = message;
    slot.hidden = !message;
  }
  for (const input of inputs) {
    input.classList.toggle("is-invalid", Boolean(message));
    if (message) input.setAttribute("aria-invalid", "true");
    else input.removeAttribute("aria-invalid");
  }
}

function updateSummary(form, message) {
  const summary = form.querySelector("[data-summary]");
  if (!summary) return;
  summary.querySelector("[data-summary-text]").textContent = message;
  summary.hidden = !message;
}

function focusFirstInvalid(form) {
  form.querySelector('[aria-invalid="true"]')?.focus();
}

document.addEventListener("submit", (event) => {
  const form = event.target;
  const rules = RULES[form.dataset?.rules];
  if (!rules) return;
  const errors = rules(fields(form));
  for (const input of form.querySelectorAll("[data-error-for]"))
    setError(
      form,
      input.dataset.errorFor,
      errors[input.dataset.errorFor] ?? "",
    );
  updateSummary(form, Object.keys(errors).length ? SUMMARY : "");
  if (Object.keys(errors).length) {
    event.preventDefault();
    focusFirstInvalid(form);
  }
});

// Editing a field clears its own error; the summary goes with the last one.
document.addEventListener("input", (event) => {
  const form = event.target.form;
  const name = event.target.name;
  if (!form || !form.querySelector(`[data-error-for="${name}"]`)) return;
  setError(form, name, "");
  if (!form.querySelector('[aria-invalid="true"]')) updateSummary(form, "");
});

// A rejected server render lands with focus on its first invalid field.
for (const form of document.forms) focusFirstInvalid(form);
