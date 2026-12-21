<script setup lang="ts">
definePageMeta({ middleware: "auth" });
const { formatPrice } = usePrice();
const { data, error } = await useFetch("/api/orders");
</script>

<template>
  <h1>Your orders</h1>
  <div
    v-if="error"
    class="alert alert-danger"
    role="alert"
  >
    {{ errorMessage(error) }}
  </div>
  <p
    v-else-if="!data?.length"
    class="alert alert-info"
    role="status"
  >
    No orders yet.
  </p>
  <div
    v-else
    class="table-responsive"
  >
    <table class="table">
      <thead>
        <tr>
          <th scope="col">Order</th>
          <th scope="col">Placed</th>
          <th scope="col">Status</th>
          <th
            scope="col"
            class="text-end"
          >
            Total
          </th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="order in data"
          :key="order.id"
        >
          <td>
            <NuxtLink :to="`/orders/${order.id}`">#{{ order.id }}</NuxtLink>
          </td>
          <td>{{ order.created_at.slice(0, 10) }}</td>
          <td>
            <span class="badge text-bg-secondary">
              {{ order.status.replace("_", " ") }}
            </span>
          </td>
          <td class="text-end">{{ formatPrice(order.total_cents) }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
