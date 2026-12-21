// Navbar toggle (no Bootstrap JS bundle), image fallback and form validation that
// applies the same rules as the server rules in internal/store/rules.go and renders messages into the page.
const RULES = {
  required: (v) => (v.trim() ? "" : "Enter a value."),
  email: (v) => {
    if (!v) return "Enter your email address.";
    return /^[^@\s]+@[^@\s]+\.[A-Za-z]{2,}$/.test(v) && v.length <= 254
      ? ""
      : "Enter a valid email address, like name@example.com.";
  },
  password: (v) => {
    if (!v) return "Enter a password.";
    return /^[0-9]{8,64}$/.test(v)
      ? ""
      : "Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.";
  },
  "login-password": (v) => (v ? "" : "Enter your password."),
  quantity: (v) =>
    /^[0-9]{1,3}$/.test(v.trim()) && +v >= 1 && +v <= 99 ? "" : "Enter a number from 1 to 99.",
  "quantity-zero": (v) =>
    /^[0-9]{1,3}$/.test(v.trim()) && +v <= 99 ? "" : "Enter a whole number.",
  // Restock takes 1 to 100000 like store.Restock; the cart quantity keeps 1 to 99.
  restock: (v) =>
    /^[0-9]{1,6}$/.test(v.trim()) && +v >= 1 && +v <= 100000
      ? ""
      : "Enter a whole number from 1 to 100000.",
  // A blank return line means zero, like the server. A typed value is whole, from 0 to 99 and within what
  // is left; the first line also asks for at least one item, as the server does.
  "return-quantity": (v, input) => {
    const text = v.trim();
    if (text && !(/^[0-9]{1,3}$/.test(text) && +text <= 99)) return "Enter a whole number.";
    if (text && +text > +input.dataset.max) return `You can return at most ${input.dataset.max}.`;
    const lines = [...input.form.querySelectorAll('[data-rule="return-quantity"]')];
    return input === lines[0] && lines.every((line) => !(+line.value.trim() > 0))
      ? "Choose at least one item to return."
      : "";
  },
  "current-password": (v) => (v ? "" : "Enter your current password."),
  // The server trims every field before validating, so the rules trim too.
  code: (v) => (/^[A-Za-z0-9]{3,20}$/.test(v.trim()) ? "" : "Use 3 to 20 letters or digits."),
  // Same ranges as promotions.rs: the kind select decides the limit of the value.
  "coupon-value": (v, input) => {
    const fixed = input.form.elements.kind.value === "fixed";
    const max = fixed ? 100000 : 100;
    return /^[0-9]{1,6}$/.test(v.trim()) && +v >= 1 && +v <= max
      ? ""
      : fixed
        ? "Enter whole currency units from 1 to 100000."
        : "Enter a percentage from 1 to 100.";
  },
  "usage-limit": (v) =>
    !v.trim() || (/^[0-9]{1,6}$/.test(v.trim()) && +v >= 1) ? "" : "Enter a whole number.",
  price: (v) => (/^[0-9]{1,6}(\.[0-9]{1,2})?$/.test(v.trim()) && +v > 0 ? "" : "Enter a price like 12.50."),
  "opt-price": (v) =>
    !v.trim() || (/^[0-9]{1,6}(\.[0-9]{1,2})?$/.test(v.trim()) && +v > 0) ? "" : "Enter a price like 12.50.",
  // A real calendar day, like the SQLite date() round trip on the server: 2030-02-31 is rejected.
  date: (v) => {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(v.trim());
    const [year, month, day] = m ? m.slice(1).map(Number) : [];
    const days = [31, year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    return m && month >= 1 && month <= 12 && day >= 1 && day <= days[month - 1]
      ? ""
      : "Enter a date like 2030-01-31.";
  },
  days: (v) => (/^[0-9]{1,3}$/.test(v.trim()) && +v >= 1 && +v <= 365 ? "" : "Enter a number of days from 1 to 365."),
  percent0: (v) => (/^[0-9]{1,3}$/.test(v.trim()) && +v <= 100 ? "" : "Enter a percentage from 0 to 100."),
  card: (v) => (/^[0-9]{16}$/.test(v.replace(/ /g, "")) ? "" : "Enter a 16-digit card number."),
};

document.querySelector(".navbar-toggler")?.addEventListener("click", (event) => {
  const button = event.currentTarget;
  const open = button.getAttribute("aria-expanded") !== "true";
  button.setAttribute("aria-expanded", String(open));
  document.getElementById(button.getAttribute("aria-controls")).classList.toggle("show", open);
});

for (const img of document.querySelectorAll("img[data-fallback]")) {
  img.addEventListener(
    "error",
    () => {
      img.src = img.dataset.fallback;
    },
    { once: true },
  );
}

function fieldError(input) {
  const rule = input.dataset.rule;
  if (input.dataset.match) {
    const other = input.form.elements[input.dataset.match];
    return input.value === other.value ? "" : "The two passwords do not match.";
  }
  if (!rule || !RULES[rule]) return "";
  const message = RULES[rule](input.value, input);
  if (message && rule === "required")
    return input.dataset.message || `Enter ${input.dataset.noun}.`;
  return message;
}

function summaryOf(form) {
  return (
    form.parentElement.querySelector("#form-summary") ?? document.getElementById("form-summary")
  );
}

function show(input, message) {
  const slot = document.getElementById(`${input.id}-error`);
  if (slot) {
    slot.textContent = message;
    slot.hidden = !message;
  }
  input.classList.toggle("is-invalid", !!message);
  if (message) input.setAttribute("aria-invalid", "true");
  else input.removeAttribute("aria-invalid");
}

function renderSummary(form) {
  const summary = summaryOf(form);
  if (!summary) return;
  const list = summary.querySelector("ul");
  list.replaceChildren();
  for (const input of form.querySelectorAll("[aria-invalid=true]")) {
    const item = document.createElement("li");
    item.dataset.for = input.name;
    item.textContent = document.getElementById(`${input.id}-error`).textContent;
    list.append(item);
  }
  summary.hidden = list.children.length === 0;
}

for (const form of document.querySelectorAll("form[data-validate]")) {
  form.addEventListener("submit", (event) => {
    let first = null;
    for (const input of form.querySelectorAll("[data-rule], [data-match]")) {
      const message = fieldError(input);
      show(input, message);
      if (message && !first) first = input;
    }
    renderSummary(form);
    if (first) {
      event.preventDefault();
      first.focus();
    }
  });
  form.addEventListener("input", (event) => {
    if (event.target.getAttribute("aria-invalid")) {
      show(event.target, "");
      renderSummary(form);
    }
  });
}

// A server-side rejection puts focus on the first invalid field.
document.querySelector("[aria-invalid=true]")?.focus();
