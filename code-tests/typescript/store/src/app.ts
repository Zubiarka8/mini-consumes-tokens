import { Catalog } from "./catalog.ts";
import { Store } from "./orders.ts";

const catalog = new Catalog();
const store = new Store(catalog);
const list = document.querySelector<HTMLUListElement>("#products")!;
const message = document.querySelector<HTMLElement>("#message")!;
const search = document.querySelector<HTMLInputElement>("#search")!;

function renderProducts(query: string = ""): void {
  list.replaceChildren();
  for (const product of catalog.search(query)) {
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.textContent = `Buy ${product.name} — $${product.price} (${product.stock} left)`;
    button.disabled = product.stock === 0;
    button.addEventListener("click", () => {
      const order = store.checkout(product.id, 1);
      message.textContent = `Order paid: $${order.total}. Revenue: $${store.revenue()}.`;
      renderProducts(search.value);
    });
    item.append(button);
    list.append(item);
  }
}
search.addEventListener("input", () => renderProducts(search.value));
renderProducts();
