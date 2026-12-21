<script setup lang="ts">
import { quantityError, wholeNumber } from "#shared/validation";

const { formatPrice } = usePrice();
const { user } = useSession();
const { data, refresh, error } = await useFetch("/api/cart");
const message = ref("");
// Line errors are keyed `line-<productId>`, the id of that line's quantity input.
const f = useFormErrors();

async function update(productId: number, raw: unknown, max = 999) {
  const key = `line-${productId}`;
  message.value = "";
  const invalid = quantityError(raw, { min: 0, max });
  if (!f.check(invalid ? { [key]: invalid } : {})) return;
  try {
    const quantity = wholeNumber(raw);
    await $fetch("/api/cart/items", {
      method: "POST",
      body: { productId, quantity, mode: "set" },
    });
    message.value = quantity ? "Quantity updated" : "Item removed";
    await refresh();
  } catch (failure) {
    f.fail(failure, { quantity: key });
  }
}
async function empty() {
  f.reset();
  try {
    await $fetch("/api/cart", { method: "DELETE" });
    message.value = "Cart emptied";
  } catch (failure) {
    f.fail(failure);
  }
  await refresh();
}
</script>

<template>
  <h1>Cart</h1>
  <div
    v-if="message"
    class="alert alert-success"
    role="status"
  >
    {{ message }}
  </div>
  <div
    v-if="f.summary.value"
    class="alert alert-danger"
    role="alert"
  >
    {{ f.summary.value }}
  </div>
  <div
    v-if="error"
    class="alert alert-danger"
    role="alert"
  >
    {{ errorMessage(error) }}
  </div>
  <p
    v-else-if="!data?.lines.length"
    class="alert alert-info"
    role="status"
  >
    Your cart is empty.
    <NuxtLink to="/">Browse the catalog</NuxtLink>
    .
  </p>
  <div
    v-else
    class="row g-4"
  >
    <div class="col-12 col-lg-8">
      <div class="table-responsive">
        <table class="table align-middle">
          <caption class="visually-hidden">Cart items</caption>
          <thead>
            <tr>
              <th scope="col">Product</th>
              <th scope="col">Price</th>
              <th scope="col">Quantity</th>
              <th scope="col"><span class="visually-hidden">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="line in data.lines"
              :key="line.product_id"
            >
              <td>
                <NuxtLink :to="`/products/${line.slug}`">
                  {{ line.name }}
                </NuxtLink>
              </td>
              <td>{{ formatPrice(line.unit_price_cents) }}</td>
              <td>
                <input
                  v-bind="f.field(`line-${line.product_id}`)"
                  class="form-control"
                  style="width: 6rem"
                  type="number"
                  inputmode="numeric"
                  min="0"
                  :max="line.stock"
                  :value="line.quantity"
                  :aria-label="`Quantity of ${line.name}`"
                  @change="
                    update(
                      line.product_id,
                      ($event.target as HTMLInputElement).value,
                      line.stock,
                    )
                  "
                />
                <FieldError
                  :id="`line-${line.product_id}`"
                  :message="f.errors[`line-${line.product_id}`]"
                />
              </td>
              <td>
                <button
                  class="btn btn-outline-danger btn-sm"
                  type="button"
                  @click="update(line.product_id, 0)"
                >
                  Remove
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <button
        class="btn btn-outline-secondary"
        type="button"
        @click="empty"
      >
        Empty cart
      </button>
    </div>
    <aside
      class="col-12 col-lg-4"
      aria-labelledby="summary"
    >
      <div class="card card-body">
        <h2
          id="summary"
          class="h5"
        >
          Summary
        </h2>
        <OrderTotals :quote="data.quote" />
        <NuxtLink
          v-if="user"
          class="btn btn-primary w-100"
          to="/checkout"
        >
          Checkout
        </NuxtLink>
        <NuxtLink
          v-else
          class="btn btn-primary w-100"
          :to="{ path: '/login', query: { next: '/checkout' } }"
        >
          Log in to check out
        </NuxtLink>
      </div>
    </aside>
  </div>
</template>
