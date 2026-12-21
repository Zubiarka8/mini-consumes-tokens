<script>
  import { enhance } from "$app/forms";
  import { STATUS_LABELS, formatPrice } from "#lib/format.js";
  import FormAlert from "#lib/components/FormAlert.svelte";
  let { data, form } = $props();

  // Cancelling is a manager-only move.
  const allowedMoves = (order) =>
    data.transitions[order.status].filter(
      (to) => data.manager || to !== "cancelled",
    );
</script>

<svelte:head><title>Admin · Fieldnote Supply</title></svelte:head>
<h1>Store admin</h1>
{#if data.manager}
  <nav
    aria-label="Admin sections"
    class="mt-4 flex flex-wrap gap-2"
  >
    <a
      class="btn-ghost"
      href="/admin/coupons"
    >
      Coupons
    </a>
    <a
      class="btn-ghost"
      href="/admin/policies"
    >
      Return policies
    </a>
  </nav>
{/if}
<div class="mt-4"><FormAlert {form} /></div>
<section class="panel mt-6 space-y-4">
  <h2>Orders</h2>
  <form
    method="GET"
    class="flex flex-wrap items-end gap-3"
    role="search"
  >
    <label class="label">
      Customer email or order
      <input
        class="input"
        name="q"
        value={data.filters.q}
      />
    </label>
    <label class="label">
      Status
      <select
        class="input"
        name="status"
      >
        <option value="">Any</option>
        {#each Object.entries(STATUS_LABELS) as [value, label] (value)}<option
            {value}
            selected={value === data.filters.status}
          >
            {label}
          </option>{/each}
      </select>
    </label>
    <button class="btn-ghost">Filter</button>
  </form>
  <div class="overflow-x-auto">
    <table class="data-table">
      <thead>
        <tr>
          <th>Order</th>
          <th>Customer</th>
          <th>Status</th>
          <th>Total</th>
          <th>Actions</th>
        </tr>
      </thead>
      <tbody>
        {#each data.orders as order (order.id)}
          <tr>
            <td><a href="/orders/{order.id}">#{order.id}</a></td>
            <td>{order.email}</td>
            <td>{STATUS_LABELS[order.status]}</td>
            <td>{formatPrice(order.total_cents)}</td>
            <td class="flex flex-wrap gap-2">
              {#each allowedMoves(order) as to (to)}
                <form
                  method="POST"
                  action="?/advance"
                  use:enhance
                >
                  <input
                    type="hidden"
                    name="orderId"
                    value={order.id}
                  />
                  <input
                    type="hidden"
                    name="status"
                    value={to}
                  />
                  <button
                    class={to === "cancelled" ? "btn-danger" : "btn-ghost"}
                  >
                    {to === "cancelled"
                      ? "Cancel"
                      : `Mark ${STATUS_LABELS[to].toLowerCase()}`}
                  </button>
                </form>
              {/each}
            </td>
          </tr>
        {:else}
          <tr><td colspan="5">No orders match.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>
{#if data.manager}
  <div class="mt-6 grid gap-6 lg:grid-cols-2">
    <section class="panel space-y-3">
      <h2>Return requests</h2>
      {#each data.returns as ret (ret.id)}
        <div class="flex flex-wrap items-center justify-between gap-2 text-sm">
          <span>
            #{ret.id} · order #{ret.order_id} · {ret.email} · {formatPrice(
              ret.refund_cents,
            )} · “{ret.reason}”
          </span>
          <form
            method="POST"
            action="?/decide"
            use:enhance
            class="flex gap-2"
          >
            <input
              type="hidden"
              name="returnId"
              value={ret.id}
            />
            <button
              class="btn"
              name="decision"
              value="approve"
            >
              Approve
            </button>
            <button
              class="btn-ghost"
              name="decision"
              value="reject"
            >
              Reject
            </button>
          </form>
        </div>
      {:else}<p
          class="text-sm text-muted-foreground"
          role="status"
        >
          No pending returns.
        </p>{/each}
    </section>
    <section class="panel space-y-3">
      <h2>Stock</h2>
      <ul class="divide-y divide-border text-sm">
        {#each data.products as product (product.id)}
          <li class="flex items-center justify-between gap-2 py-2">
            <span>{product.name} · {product.stock} in stock</span>
            <form
              method="POST"
              action="?/restock"
              use:enhance
              class="flex gap-2"
            >
              <input
                type="hidden"
                name="productId"
                value={product.id}
              />
              <label
                class="sr-only"
                for="restock-{product.id}"
              >
                Restock {product.name}
              </label>
              <input
                id="restock-{product.id}"
                class="input mt-0 w-20"
                type="number"
                name="quantity"
                min="1"
                value="5"
              />
              <button class="btn-ghost">Restock</button>
            </form>
          </li>
        {/each}
      </ul>
    </section>
  </div>
{/if}
