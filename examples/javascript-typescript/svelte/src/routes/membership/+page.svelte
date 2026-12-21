<script>
  import { enhance } from "$app/forms";
  import { formatPrice } from "#lib/format.js";
  import FormAlert from "#lib/components/FormAlert.svelte";
  let { data, form } = $props();
</script>

<svelte:head><title>Membership · Fieldnote Supply</title></svelte:head>
<h1>Membership</h1>
<p class="mt-2 text-muted-foreground">
  Members get a discount on every order, members-only products and coupons.
</p>
<div class="mt-4"><FormAlert {form} /></div>
{#if data.current}<p
    class="alert-success mt-4"
    role="status"
  >
    You are on the {data.current.name} plan.
  </p>{/if}
<div class="mt-6 grid gap-6 md:grid-cols-2">
  {#each data.plans as plan (plan.code)}
    <section class="panel space-y-3">
      <h2>{plan.name}</h2>
      <p class="text-2xl font-semibold">
        {formatPrice(plan.price_cents)}
        <span class="text-sm font-normal text-muted-foreground">per year</span>
      </p>
      <ul class="list-inside list-disc text-sm">
        <li>{plan.discount_percent}% off every order</li>
        <li>
          {plan.free_shipping ? "Free shipping" : "Free shipping from €50"}
        </li>
      </ul>
      {#if !data.user}
        <a
          class="btn"
          href="/login?next=/membership"
        >
          Log in to join
        </a>
      {:else if !data.current}
        <form
          method="POST"
          action="?/join"
          use:enhance
          class="space-y-2"
        >
          <input
            type="hidden"
            name="plan"
            value={plan.code}
          />
          <label class="label">
            Card number (simulated)
            <input
              class="input"
              name="card"
              inputmode="numeric"
              required
            />
          </label>
          <button class="btn">Join {plan.name}</button>
        </form>
      {/if}
    </section>
  {/each}
</div>
