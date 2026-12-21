<script setup>
import { formatMoney } from "../../shared/money.js";
import { api } from "../api/client.js";
import StatusMessage from "../components/StatusMessage.vue";
import { useResource } from "../composables/useResource.js";

const { data: orders, error, loading } = useResource(() => api("/orders"));
</script>

<template>
  <h1>Your orders</h1>
  <StatusMessage
    :loading="loading"
    :error="error"
    :empty="orders && !orders.length ? 'You have no orders yet.' : ''"
  />
  <ul
    v-if="orders?.length"
    class="list"
  >
    <li
      v-for="order in orders"
      :key="order.id"
    >
      <RouterLink :to="{ name: 'order', params: { id: order.id } }">
        {{ order.number }}
      </RouterLink>
      — {{ new Date(order.created_at).toLocaleDateString("en-IE") }} —
      {{ formatMoney(order.total_cents) }} —
      <span class="badge rounded-pill text-bg-secondary">
        {{ order.shipment_status.replace("_", " ") }}
      </span>
    </li>
  </ul>
</template>
