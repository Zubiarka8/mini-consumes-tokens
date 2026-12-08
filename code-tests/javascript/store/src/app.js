import { Catalog } from "./catalog.js";
import { Store } from "./orders.js";

const catalog = new Catalog();
const store = new Store(catalog);
const list = document.querySelector("#products");
const message = document.querySelector("#message");

function renderProducts(query = "") {
  list.replaceChildren();
  for (const product of catalog.search(query)) {
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.textContent = `Buy ${product.name} — $${product.price} (${product.stock} left)`;
    button.disabled = product.stock === 0;
    button.addEventListener("click", () => {
      const order = store.checkout(product.id, 1);
      message.textContent = `Order paid: $${order.total}. Revenue: $${store.revenue()}.`;
      renderProducts(document.querySelector("#search").value);
    });
    item.append(button);
    list.append(item);
  }
}

document
  .querySelector("#search")
  .addEventListener("input", (event) => renderProducts(event.target.value));
renderProducts();
