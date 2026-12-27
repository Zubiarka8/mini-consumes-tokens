// Adds a "Check connection" button to checkout. It only reads /health and reports: the order form is
// never changed or submitted, so without JavaScript (or when the check fails) placing the order works as before.
(function () {
  // A stalled request must settle: without a timeout the status would stay "Checking…" and the
  // pending guard would block every retry.
  const TIMEOUT_MS = 5000;
  function checkConnection(onResult) {
    const xhr = new XMLHttpRequest();
    xhr.open("GET", "/health");
    xhr.timeout = TIMEOUT_MS;
    xhr.onload = () => onResult(xhr.status === 200);
    xhr.onerror = xhr.ontimeout = xhr.onabort = () => onResult(false);
    xhr.send();
  }

  const form = document.querySelector('form[action="/checkout"]');
  if (!form || typeof XMLHttpRequest === "undefined") return;

  const status = document.createElement("span");
  status.className = "ms-2";
  status.setAttribute("role", "status");
  const button = document.createElement("button");
  button.type = "button";
  button.className = "btn btn-outline-secondary";
  button.textContent = "Check connection";
  const holder = document.createElement("p");
  holder.className = "mt-3";
  holder.append(button, status);
  form.after(holder);

  let pending = false;
  button.addEventListener("click", () => {
    // One check at a time; aria-disabled keeps the button focusable for keyboard users.
    if (pending) return;
    pending = true;
    button.setAttribute("aria-disabled", "true");
    status.textContent = "Checking\u2026";
    checkConnection((ok) => {
      status.textContent = ok
        ? "The store is reachable."
        : "Could not reach the store. Your order has not been placed.";
      pending = false;
      button.removeAttribute("aria-disabled");
    });
  });
})();
