// Adds a "Check stock now" button to the cart. It only reads and reports: the cart is never
// changed, and checkout still validates stock on the server, so without JavaScript nothing is lost.
(function () {
  // A stalled request must settle: without a timeout the status would stay "Checking stock…"
  // and the pending guard would block every retry.
  const TIMEOUT_MS = 5000;
  function readStock(slug) {
    return axios.get(`/stock/${encodeURIComponent(slug)}`, {
      timeout: TIMEOUT_MS,
    });
  }

  const rows = [...document.querySelectorAll("tr[data-slug]")];
  const table = document.querySelector("table");
  if (!rows.length || !table || typeof axios === "undefined") return;

  const status = document.createElement("span");
  status.className = "ms-2";
  status.setAttribute("role", "status");
  const button = document.createElement("button");
  button.type = "button";
  button.className = "btn btn-outline-secondary";
  button.textContent = "Check stock now";
  const holder = document.createElement("p");
  holder.append(button, status);
  table.closest(".table-responsive").after(holder);

  let pending = false;
  button.addEventListener("click", async () => {
    // One check at a time; aria-disabled keeps the button focusable for keyboard users.
    if (pending) return;
    pending = true;
    button.setAttribute("aria-disabled", "true");
    status.textContent = "Checking stock\u2026";
    try {
      const levels = await Promise.all(
        rows.map((row) => readStock(row.dataset.slug)),
      );
      const short = rows.flatMap((row, i) => {
        // The saved quantity (the value attribute), not text typed but not yet submitted.
        // The saved quantity (value attribute), not text typed but not yet submitted.
        const wanted = Number(
          row.querySelector("input[name=quantity]").getAttribute("value"),
        );
        const have = levels[i].data.stock;
        return wanted > have
          ? [
              `${row.querySelector("a").textContent} (${have} in stock, ${wanted} in cart)`,
            ]
          : [];
      });
      status.textContent = short.length
        ? `Not enough stock for: ${short.join(", ")}.`
        : "Everything in your cart is in stock.";
    } catch {
      status.textContent = "Could not check stock. Your cart is unchanged.";
    } finally {
      pending = false;
      button.removeAttribute("aria-disabled");
    }
  });
})();
