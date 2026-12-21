<script>
  import { enhance } from "$app/forms";
  import FormAlert from "#lib/components/FormAlert.svelte";
  let { data, form } = $props();
  const fields = $derived(form?.fields ?? {});
</script>

<svelte:head>
  <title>Return policies · Admin · Fieldnote Supply</title>
</svelte:head>
<nav
  aria-label="Breadcrumb"
  class="mb-4 text-sm"
>
  <a href="/admin">Admin</a>
  / Return policies
</nav>
<h1>Return policies</h1>
<p class="mt-2 max-w-prose text-sm text-muted-foreground">
  Each order keeps the policy version that was active when it was paid. Versions
  never change; publish a new one to change the terms for new orders.
</p>
<div class="mt-4"><FormAlert {form} /></div>
<div class="mt-6 grid gap-6 lg:grid-cols-3">
  <section class="panel lg:col-span-2">
    <h2>Versions</h2>
    <ul class="mt-3 divide-y divide-border">
      {#each data.policies as policy (policy.id)}
        <li
          class="flex flex-wrap items-center justify-between gap-3 py-3 text-sm"
        >
          <span>
            <span class="font-medium">v{policy.version}</span>
            · {policy.window_days}
            days · {policy.restocking_fee_percent}% restocking fee · {policy.orders}
            orders
          </span>
          {#if policy.active}
            <span
              class="rounded bg-success/10 px-2 py-1 text-xs font-medium text-success"
            >
              Active
            </span>
          {:else}
            <form
              method="POST"
              action="?/activate"
              use:enhance
            >
              <input
                type="hidden"
                name="policyId"
                value={policy.id}
              />
              <button class="btn-ghost">Activate v{policy.version}</button>
            </form>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
  <section class="panel space-y-4">
    <h2>Publish a new version</h2>
    <form
      method="POST"
      action="?/publish"
      use:enhance={() =>
        async ({ update }) =>
          update({ reset: false })}
      class="space-y-4"
      novalidate
    >
      <label class="label">
        Return window (days)
        <input
          class="input"
          type="number"
          name="windowDays"
          min="1"
          max="365"
          value={form?.values?.windowDays ?? ""}
          aria-invalid={Boolean(fields.windowDays)}
        />
        {#if fields.windowDays}<span class="field-error">
            {fields.windowDays}
          </span>{/if}
      </label>
      <label class="label">
        Restocking fee (%)
        <input
          class="input"
          type="number"
          name="feePercent"
          min="0"
          max="50"
          value={form?.values?.feePercent ?? ""}
          aria-invalid={Boolean(fields.feePercent)}
        />
        {#if fields.feePercent}<span class="field-error">
            {fields.feePercent}
          </span>{/if}
      </label>
      <button class="btn w-full">Publish and activate</button>
    </form>
  </section>
</div>
