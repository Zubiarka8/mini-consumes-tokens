<script setup lang="ts">
import { validateRestock } from "#shared/validation";

definePageMeta({ middleware: "auth", roles: ["support", "manager"] });
const { formatPrice } = usePrice();
const { isManager } = useSession();
const filters = reactive({ q: "", status: "" });
const { data, refresh } = await useFetch("/api/admin/orders", {
  query: filters,
});
const next: Record<string, string[]> = {
  pending: ["packed", "cancelled"],
  packed: ["in_transit", "cancelled"],
  in_transit: ["delivered"],
};
const restockForm = reactive<{ productId: number; quantity: number | string }>({
  productId: 0,
  quantity: 5,
});
const f = useFormErrors();
async function submitRestock() {
  message.value = null;
  if (!f.check(validateRestock(restockForm))) return;
  try {
    await $fetch("/api/admin/restock", { method: "POST", body: restockForm });
    message.value = { kind: "success", text: "Stock updated" };
    await refresh();
  } catch (problem) {
    f.fail(problem);
  }
}
const message = ref<{ kind: string; text: string } | null>(null);

async function run(action: () => Promise<unknown>, success: string) {
  try {
    await action();
    message.value = { kind: "success", text: success };
    await refresh();
  } catch (problem) {
    message.value = { kind: "danger", text: errorMessage(problem) };
  }
}
</script>

<template>
  <h1>Administration</h1>
  <div
    v-if="message"
    :class="`alert alert-${message.kind}`"
    :role="message.kind === 'danger' ? 'alert' : 'status'"
  >
    {{ message.text }}
  </div>
  <form
    class="row g-2 mb-3"
    role="search"
    @submit.prevent
  >
    <div class="col-12 col-md-6">
      <label
        class="form-label"
        for="search"
      >
        Search orders
      </label>
      <input
        id="search"
        v-model.lazy="filters.q"
        class="form-control"
        type="search"
        placeholder="Email or order number"
      />
    </div>
    <div class="col-12 col-md-3">
      <label
        class="form-label"
        for="status"
      >
        Status
      </label>
      <select
        id="status"
        v-model="filters.status"
        class="form-select"
      >
        <option value="">Any</option>
        <option
          v-for="status in [
            'pending',
            'packed',
            'in_transit',
            'delivered',
            'cancelled',
          ]"
          :key="status"
          :value="status"
        >
          {{ status.replace("_", " ") }}
        </option>
      </select>
    </div>
  </form>
  <p
    v-if="!data?.orders.length"
    class="alert alert-info"
    role="status"
  >
    No orders match.
  </p>
  <div
    v-else
    class="table-responsive mb-4"
  >
    <table class="table align-middle">
      <thead>
        <tr>
          <th scope="col">Order</th>
          <th scope="col">Customer</th>
          <th scope="col">Status</th>
          <th scope="col">Total</th>
          <th scope="col">Shipment</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="order in data.orders"
          :key="order.id"
        >
          <td>
            <NuxtLink :to="`/orders/${order.id}`">#{{ order.id }}</NuxtLink>
          </td>
          <td>{{ order.email }}</td>
          <td>{{ order.status.replace("_", " ") }}</td>
          <td>{{ formatPrice(order.total_cents) }}</td>
          <td class="d-flex flex-wrap gap-1">
            <button
              v-for="status in next[order.status] ?? []"
              :key="status"
              class="btn btn-sm btn-outline-primary"
              type="button"
              @click="
                run(
                  () =>
                    $fetch(`/api/admin/orders/${order.id}/shipment`, {
                      method: 'POST',
                      body: { status },
                    }),
                  `Order #${order.id} is now ${status.replace('_', ' ')}`,
                )
              "
            >
              {{ status.replace("_", " ") }}
            </button>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
  <div
    v-if="isManager"
    class="row g-4"
  >
    <section
      class="col-12 col-lg-7"
      aria-labelledby="returns"
    >
      <h2
        id="returns"
        class="h4"
      >
        Pending returns
      </h2>
      <p
        v-if="!data?.returns.length"
        class="text-body-secondary"
      >
        No returns waiting.
      </p>
      <ul class="list-group">
        <li
          v-for="item in data?.returns"
          :key="item.id"
          class="list-group-item d-flex flex-wrap gap-2 justify-content-between align-items-center"
        >
          <span>
            Order #{{ item.order_id }} · {{ item.quantity }} × {{ item.name }} ·
            refund {{ formatPrice(item.refund_cents) }} · “{{ item.reason }}”
          </span>
          <span class="d-flex gap-1">
            <button
              class="btn btn-sm btn-success"
              type="button"
              @click="
                run(
                  () =>
                    $fetch(`/api/admin/returns/${item.id}`, {
                      method: 'POST',
                      body: { approve: true },
                    }),
                  'Return approved, stock restored and refund issued',
                )
              "
            >
              Approve
            </button>
            <button
              class="btn btn-sm btn-outline-danger"
              type="button"
              @click="
                run(
                  () =>
                    $fetch(`/api/admin/returns/${item.id}`, {
                      method: 'POST',
                      body: { approve: false },
                    }),
                  'Return rejected',
                )
              "
            >
              Reject
            </button>
          </span>
        </li>
      </ul>
    </section>
    <section
      class="col-12 col-lg-5"
      aria-labelledby="restock"
    >
      <h2
        id="restock"
        class="h4"
      >
        Restock
      </h2>
      <div
        v-if="f.summary.value"
        class="alert alert-danger"
        role="alert"
      >
        {{ f.summary.value }}
      </div>
      <form
        class="row g-2 align-items-start"
        novalidate
        @submit.prevent="submitRestock"
      >
        <div class="col-12">
          <label
            class="form-label"
            for="productId"
          >
            Product
          </label>
          <select
            v-model="restockForm.productId"
            v-bind="f.field('productId')"
            class="form-select"
            @change="f.clear('productId')"
          >
            <option
              :value="0"
              disabled
            >
              Choose…
            </option>
            <option
              v-for="item in data?.stock"
              :key="item.id"
              :value="item.id"
            >
              {{ item.name }} ({{ item.stock }} in stock)
            </option>
          </select>
          <FieldError
            id="productId"
            :message="f.errors.productId"
          />
        </div>
        <div class="col-6">
          <label
            class="form-label"
            for="quantity"
          >
            Quantity
          </label>
          <input
            v-model="restockForm.quantity"
            v-bind="f.field('quantity')"
            class="form-control"
            type="number"
            inputmode="numeric"
            min="1"
            max="1000"
          />
          <FieldError
            id="quantity"
            :message="f.errors.quantity"
          />
        </div>
        <div class="col-6 align-self-end">
          <button
            class="btn btn-primary w-100"
            type="submit"
          >
            Restock
          </button>
        </div>
      </form>
    </section>
  </div>
</template>
