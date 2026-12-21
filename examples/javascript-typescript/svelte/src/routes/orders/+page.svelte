<script>
  import { STATUS_LABELS, formatDate, formatPrice } from "#lib/format.js";
  let { data } = $props();
</script>

<svelte:head><title>Orders · Fieldnote Supply</title></svelte:head>
<h1>Your orders</h1>
{#if data.orders.length}
  <div class="panel mt-6 overflow-x-auto">
    <table class="data-table">
      <thead>
        <tr>
          <th>Order</th>
          <th>Date</th>
          <th>Status</th>
          <th>Total</th>
        </tr>
      </thead>
      <tbody>
        {#each data.orders as order (order.id)}
          <tr>
            <td><a href="/orders/{order.id}">#{order.id}</a></td>
            <td>{formatDate(order.created_at)}</td>
            <td>{STATUS_LABELS[order.status]}</td>
            <td>{formatPrice(order.total_cents)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{:else}
  <p
    class="panel mt-6"
    role="status"
  >
    No orders yet. <a href="/">Start shopping</a>
    .
  </p>
{/if}
