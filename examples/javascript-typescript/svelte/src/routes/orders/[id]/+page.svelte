<script>
  import { enhance } from "$app/forms";
  import { STATUS_LABELS, formatDate, formatPrice } from "#lib/format.js";
  import FormAlert from "#lib/components/FormAlert.svelte";

  let { data, form } = $props();
  const order = $derived(data.order);
  const mine = $derived(order.user_id === data.user.id);
  const canReturn = $derived(
    mine &&
      order.status === "delivered" &&
      Object.values(data.open).some((open) => open > 0),
  );
</script>

<svelte:head><title>Order #{order.id} · Fieldnote Supply</title></svelte:head>
{#if data.placed}<p
    class="alert-success mb-4"
    role="status"
  >
    Thank you! Order #{order.id} is confirmed and a confirmation email is on its way.
  </p>{/if}
<h1>Order #{order.id}</h1>
<p class="mt-1 text-sm text-muted-foreground">
  Placed {formatDate(order.created_at)} · {STATUS_LABELS[
    order.status
  ]}{order.tracking_number ? ` · Tracking ${order.tracking_number}` : ""}
</p>
<div class="mt-4"><FormAlert {form} /></div>
<div class="mt-6 grid gap-6 lg:grid-cols-3">
  <section class="panel overflow-x-auto lg:col-span-2">
    <h2>Items</h2>
    <form
      method="POST"
      action="?/requestReturn"
      use:enhance
    >
      <table class="data-table mt-3">
        <thead>
          <tr>
            <th>Item</th>
            <th>Qty</th>
            <th>Paid</th>
            {#if canReturn}<th>Return</th>{/if}
          </tr>
        </thead>
        <tbody>
          {#each order.lines as line (line.id)}
            <tr>
              <td>{line.name}</td>
              <td>{line.quantity}</td>
              <td>{formatPrice(line.paid_cents)}</td>
              {#if canReturn}<td>
                  <label
                    class="sr-only"
                    for="ret-{line.id}"
                  >
                    Return quantity of {line.name}
                  </label>
                  <input
                    id="ret-{line.id}"
                    class="input mt-0 w-20"
                    type="number"
                    name="line-{line.id}"
                    min="0"
                    max={data.open[line.id]}
                    value="0"
                  />
                </td>{/if}
            </tr>
          {/each}
        </tbody>
      </table>
      {#if canReturn}
        <label class="label mt-3">
          Reason
          <input
            class="input"
            name="reason"
          />
        </label>
        <button class="btn mt-3">Request return</button>
      {/if}
    </form>
  </section>
  <aside class="panel space-y-3 text-sm">
    <h2>Summary</h2>
    <p>
      Subtotal {formatPrice(order.subtotal_cents)} · Discount −{formatPrice(
        order.discount_cents,
      )} · Shipping {formatPrice(order.shipping_cents)}
    </p>
    <p class="text-base font-semibold">
      Total {formatPrice(order.total_cents)}
    </p>
    {#if order.refunded_cents}<p class="text-success">
        Refunded {formatPrice(order.refunded_cents)}
      </p>{/if}
    <p class="text-muted-foreground">{order.address}</p>
    {#if mine && ["pending", "packed"].includes(order.status)}
      <form
        method="POST"
        action="?/cancel"
        use:enhance
      >
        <button class="btn-danger">Cancel order</button>
      </form>
    {/if}
    <h2>Tracking</h2>
    <ol class="space-y-1">
      {#each order.events as event, i (i)}<li>
          {formatDate(event.created_at)} · {STATUS_LABELS[event.to_status]}
        </li>{/each}
    </ol>
    {#if order.returns.length}
      <h2>Returns</h2>
      <ul>
        {#each order.returns as ret (ret.id)}<li>
            #{ret.id} · {ret.status} · {formatPrice(ret.refund_cents)}
          </li>{/each}
      </ul>
    {/if}
  </aside>
</div>
