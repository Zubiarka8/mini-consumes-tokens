<script setup>
import { reactive, ref } from "vue";
import { formatMoney } from "../../shared/money.js";
import {
  RESTOCK_MAX,
  SHIPMENT_STATUSES as STATUSES,
  validateOrderFilter,
  validateRestock,
  wholeNumber,
} from "../../shared/validation.js";
import { api, onField, queryString, rejectIfInvalid } from "../api/client.js";
import FormField from "../components/FormField.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useAction, useResource } from "../composables/useResource.js";
import { useSessionStore } from "../stores/session.js";

const session = useSessionStore();
const filters = reactive({ q: "", status: "" });
const {
  data: orders,
  error,
  loading,
} = useResource(() => api(`/orders${queryString(filters)}`), filters);
const returns = session.isManager
  ? useResource(() => api("/admin/returns"))
  : null;
const restockForm = reactive({ slug: "", quantity: "5" });
const restock = useAction(async () => {
  rejectIfInvalid(validateRestock(restockForm));
  const result = await api(
    `/admin/products/${encodeURIComponent(restockForm.slug.trim())}/restock`,
    { method: "POST", body: { quantity: wholeNumber(restockForm.quantity) } },
  ).catch(onField("slug", 404));
  return `${result.slug} now has ${result.stock} in stock.`;
});
const decide = useAction(async (id, decision) => {
  const result = await api(`/admin/returns/${id}`, {
    method: "POST",
    body: { decision },
  });
  await returns.reload();
  return `Return #${result.id} ${result.status}.`;
});
const q = ref("");
// The list reloads only once the filter passes the same rules the API applies.
const filter = useAction(() => {
  rejectIfInvalid(validateOrderFilter({ q: q.value, status: filters.status }));
  filters.q = q.value;
});
</script>

<template>
  <h1>Admin</h1>
  <h2>Orders</h2>
  <form
    class="filters"
    role="search"
    novalidate
    @submit.prevent="filter.run()"
  >
    <FormField
      id="admin-q"
      v-model="q"
      label="Order number or email"
      type="search"
      :error="filter.fieldErrors.value.q"
      @edit="filter.clearField('q')"
    />
    <label class="form-label">
      Shipment
      <select
        v-model="filters.status"
        class="form-select"
      >
        <option value="">Any</option>
        <option
          v-for="status in STATUSES"
          :key="status"
          :value="status"
        >
          {{ status.replace("_", " ") }}
        </option>
      </select>
    </label>
    <button
      type="submit"
      class="btn btn-primary"
    >
      Filter
    </button>
  </form>
  <p
    v-if="filter.error.value"
    class="alert alert-danger"
    role="alert"
  >
    {{ filter.error.value }}
  </p>
  <StatusMessage
    :loading="loading"
    :error="error"
    :empty="orders && !orders.length ? 'No orders match.' : ''"
  />
  <div
    v-if="orders?.length"
    class="table-responsive"
  >
    <table class="table align-middle">
      <thead>
        <tr>
          <th scope="col">Order</th>
          <th scope="col">Customer</th>
          <th scope="col">Total</th>
          <th scope="col">Shipment</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="order in orders"
          :key="order.id"
        >
          <td>
            <RouterLink :to="{ name: 'order', params: { id: order.id } }">
              {{ order.number }}
            </RouterLink>
          </td>
          <td>{{ order.email }}</td>
          <td>{{ formatMoney(order.total_cents) }}</td>
          <td>{{ order.shipment_status.replace("_", " ") }}</td>
        </tr>
      </tbody>
    </table>
  </div>

  <template v-if="session.isManager">
    <h2>Returns awaiting a decision</h2>
    <StatusMessage
      :error="returns.error.value || decide.error.value"
      :empty="
        returns.data.value && !returns.data.value.length
          ? 'No pending returns.'
          : ''
      "
    />
    <p
      v-if="decide.message.value"
      class="status ok"
      role="status"
    >
      {{ decide.message.value }}
    </p>
    <ul
      v-if="returns.data.value?.length"
      class="list"
    >
      <li
        v-for="item in returns.data.value"
        :key="item.id"
      >
        #{{ item.id }} for
        <RouterLink :to="{ name: 'order', params: { id: item.order_id } }">
          {{ item.number }}
        </RouterLink>
        — {{ formatMoney(item.refund_cents) }} — {{ item.reason }}
        <button
          type="button"
          @click="decide.run(item.id, 'approve')"
          class="btn btn-primary"
        >
          Approve
        </button>
        <button
          type="button"
          class="btn btn-link"
          @click="decide.run(item.id, 'reject')"
        >
          Reject
        </button>
      </li>
    </ul>
    <h2>Restock</h2>
    <form
      class="actions"
      novalidate
      @submit.prevent="restock.run()"
    >
      <FormField
        id="restock-slug"
        v-model="restockForm.slug"
        label="Product slug"
        placeholder="brass-pencil-case"
        autocomplete="off"
        :error="restock.fieldErrors.value.slug"
        @edit="restock.clearField('slug')"
      />
      <FormField
        id="restock-quantity"
        v-model="restockForm.quantity"
        label="Quantity"
        type="number"
        inputmode="numeric"
        min="1"
        :max="RESTOCK_MAX"
        :error="restock.fieldErrors.value.quantity"
        @edit="restock.clearField('quantity')"
      />
      <button
        type="submit"
        class="btn btn-primary"
      >
        Restock
      </button>
    </form>
    <p
      v-if="restock.message.value"
      class="status ok"
      role="status"
    >
      {{ restock.message.value }}
    </p>
    <p
      v-if="restock.error.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ restock.error.value }}
    </p>
  </template>
</template>
