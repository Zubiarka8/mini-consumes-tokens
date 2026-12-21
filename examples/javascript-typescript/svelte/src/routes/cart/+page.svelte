<script>
  import { enhance } from "$app/forms";
  import { formatPrice } from "#lib/format.js";
  import { withFeedback } from "#lib/feedback.svelte.js";
  import CartSummary from "#lib/components/CartSummary.svelte";
  import FormAlert from "#lib/components/FormAlert.svelte";

  let { data, form } = $props();
  let submitting = $state(false);
</script>

<svelte:head><title>Cart · Fieldnote Supply</title></svelte:head>
<h1>Your cart</h1>
{#if !data.lines.length}
  <p
    class="panel mt-6"
    role="status"
  >
    Your cart is empty. <a href="/">Browse the catalog</a>
    .
  </p>
{:else}
  <div class="mt-6 grid gap-6 lg:grid-cols-3">
    <section class="panel lg:col-span-2">
      <h2 class="sr-only">Items</h2>
      <ul class="divide-y divide-border">
        {#each data.lines as line (line.product_id)}
          <li class="flex flex-wrap items-center justify-between gap-3 py-3">
            <a
              href="/products/{line.slug}"
              class="font-medium"
            >
              {line.name}
            </a>
            <span class="flex flex-wrap items-center gap-2">
              <form
                method="POST"
                action="?/update"
                use:enhance={withFeedback}
                class="flex items-center gap-2"
              >
                <input
                  type="hidden"
                  name="productId"
                  value={line.product_id}
                />
                <label
                  class="sr-only"
                  for="qty-{line.product_id}"
                >
                  Quantity of {line.name}
                </label>
                <input
                  id="qty-{line.product_id}"
                  class="input mt-0 w-20"
                  type="number"
                  name="quantity"
                  min="0"
                  max={line.stock}
                  value={line.quantity}
                />
                <button class="btn-ghost">Update</button>
              </form>
              <form
                method="POST"
                action="?/remove"
                use:enhance={withFeedback}
              >
                <input
                  type="hidden"
                  name="productId"
                  value={line.product_id}
                />
                <button class="btn-ghost">Remove</button>
              </form>
              <span class="w-20 text-right font-medium">
                {formatPrice(line.line_cents)}
              </span>
            </span>
          </li>
        {/each}
      </ul>
      <form
        method="POST"
        action="?/empty"
        use:enhance={withFeedback}
        class="mt-4"
      >
        <button class="btn-ghost">Empty cart</button>
      </form>
    </section>
    <aside class="panel space-y-4">
      <h2>Summary</h2>
      <form
        method="GET"
        action="/cart"
        class="flex items-end gap-2"
      >
        <label class="label flex-1">
          Coupon
          <input
            class="input"
            name="coupon"
            value={data.couponCode}
            aria-describedby="coupon-status"
          />
        </label>
        <button class="btn-ghost">Apply</button>
      </form>
      <p
        id="coupon-status"
        class="text-sm {data.couponError ? 'text-destructive' : 'text-success'}"
        role="status"
      >
        {data.couponError ||
          (data.coupon ? `${data.coupon.code} applied.` : "")}
      </p>
      {#if data.plan}<p class="text-sm text-success">
          {data.plan.name}: {data.plan.discount_percent}% off{data.plan
            .free_shipping
            ? ", free shipping"
            : ""}.
        </p>{/if}
      <CartSummary totals={data.totals} />
      {#if !data.user}
        <a
          class="btn w-full"
          href="/login?next=/cart"
        >
          Log in to check out
        </a>
      {:else if !data.addresses.length}
        <p class="text-sm">
          Add a delivery address in <a href="/account">your account</a>
          to check out.
        </p>
      {:else}
        <FormAlert {form} />
        <form
          method="POST"
          action="?/checkout"
          class="space-y-3"
          use:enhance={() => {
            submitting = true;
            return async ({ update }) => {
              await update({ reset: false });
              submitting = false;
            };
          }}
        >
          <input
            type="hidden"
            name="checkoutKey"
            value={data.checkoutKey}
          />
          <input
            type="hidden"
            name="coupon"
            value={data.coupon?.code ?? ""}
          />
          <label class="label">
            Deliver to
            <select
              class="input"
              name="addressId"
            >
              {#each data.addresses as address (address.id)}<option
                  value={address.id}
                  selected={Boolean(address.is_default)}
                >
                  {address.label}: {address.line1}
                </option>{/each}
            </select>
          </label>
          <label class="label">
            Card number (simulated)
            <input
              class="input"
              name="card"
              inputmode="numeric"
              autocomplete="off"
              placeholder="4242 4242 4242 4242"
              required
            />
          </label>
          <p class="text-xs text-muted-foreground">
            Any 12–19 digits pay; 4000 0000 0000 0002 is declined.
          </p>
          <button
            class="btn w-full"
            disabled={submitting}
          >
            {submitting
              ? "Placing order…"
              : `Pay ${formatPrice(data.totals.total)}`}
          </button>
        </form>
      {/if}
    </aside>
  </div>
{/if}
