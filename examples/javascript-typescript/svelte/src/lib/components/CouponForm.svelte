<script>
  import { enhance } from "$app/forms";

  let {
    values = {},
    fields = {},
    action = "",
    submitLabel = "Save coupon",
  } = $props();
  let kind = $state(values.kind ?? "percent");
  const inputs = [
    ["code", "Code", "text", "e.g. WINTER10"],
    ["startsAt", "Starts", "date", ""],
    ["endsAt", "Ends", "date", ""],
    ["minSubtotal", "Minimum subtotal (€)", "text", "0.00"],
    ["usageLimit", "Usage limit", "number", "Unlimited"],
  ];
</script>

<form
  method="POST"
  {action}
  use:enhance={() =>
    async ({ update }) =>
      update({ reset: false })}
  class="grid gap-4 sm:grid-cols-2"
  novalidate
>
  {#each inputs as [name, label, type, placeholder] (name)}
    <label class="label">
      {label}
      <input
        class="input"
        {type}
        {name}
        {placeholder}
        value={values[name] ?? ""}
        min={type === "number" ? 1 : undefined}
        inputmode={name === "minSubtotal" ? "decimal" : undefined}
        aria-invalid={Boolean(fields[name])}
        aria-describedby="{name}-error"
      />
      {#if fields[name]}<span
          id="{name}-error"
          class="field-error"
        >
          {fields[name]}
        </span>{/if}
    </label>
  {/each}
  <label class="label">
    Type
    <select
      class="input"
      name="kind"
      bind:value={kind}
      aria-invalid={Boolean(fields.kind)}
    >
      <option value="percent">Percent off</option>
      <option value="fixed">Fixed amount off</option>
    </select>
    {#if fields.kind}<span class="field-error">{fields.kind}</span>{/if}
  </label>
  <label class="label">
    {kind === "fixed" ? "Amount (€)" : "Percent"}
    <input
      class="input"
      name="amount"
      inputmode="decimal"
      value={values.amount ?? ""}
      aria-invalid={Boolean(fields.amount)}
      aria-describedby="amount-error"
    />
    {#if fields.amount}<span
        id="amount-error"
        class="field-error"
      >
        {fields.amount}
      </span>{/if}
  </label>
  <label class="flex min-h-10 items-center gap-2 text-sm">
    <input
      type="checkbox"
      name="membersOnly"
      class="size-5"
      checked={values.membersOnly === "on"}
    />
    Members only
  </label>
  <button class="btn sm:col-span-2">{submitLabel}</button>
</form>
