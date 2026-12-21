<script>
  import { enhance } from "$app/forms";
  import FormAlert from "#lib/components/FormAlert.svelte";
  let { data, form } = $props();

  const addressFields = [
    ["label", "Label"],
    ["line1", "Street"],
    ["city", "City"],
    ["postcode", "Postcode"],
    ["country", "Country"],
  ];
  const fields = $derived(form?.fields ?? {});
</script>

<svelte:head><title>Account · Fieldnote Supply</title></svelte:head>
<h1>Your account</h1>
<div class="mt-6 grid gap-6 md:grid-cols-2">
  <section class="panel space-y-2">
    <h2>Profile</h2>
    <p>{data.user.name}</p>
    <p class="text-sm text-muted-foreground">
      {data.user.email} · {data.user.role}{data.user.plan
        ? ` · ${data.user.plan} plan`
        : ""}
    </p>
  </section>
  <section class="panel space-y-4">
    <h2>Addresses</h2>
    <FormAlert {form} />
    {#if data.addresses.length}
      <ul class="space-y-2">
        {#each data.addresses as address (address.id)}
          <li class="flex items-center justify-between gap-2 text-sm">
            <span>
              {address.label}: {address.line1}, {address.postcode}
              {address.city}
            </span>
            {#if address.is_default}<span
                class="rounded bg-success/10 px-2 text-xs text-success"
              >
                Default
              </span>
            {:else}<form
                method="POST"
                action="?/makeDefault"
                use:enhance
              >
                <input
                  type="hidden"
                  name="addressId"
                  value={address.id}
                />
                <button class="btn-ghost">Make default</button>
              </form>{/if}
          </li>
        {/each}
      </ul>
    {:else}<p
        class="text-sm text-muted-foreground"
        role="status"
      >
        No addresses yet. Add one to check out.
      </p>{/if}
    <form
      method="POST"
      action="?/addAddress"
      use:enhance
      class="grid gap-3 sm:grid-cols-2"
    >
      {#each addressFields as [name, label] (name)}
        <label class="label">
          {label}
          <input
            class="input"
            {name}
            value={form?.values?.[name] ?? ""}
            aria-invalid={Boolean(fields[name])}
          />
          {#if fields[name]}<span class="field-error">{fields[name]}</span>{/if}
        </label>
      {/each}
      <label class="flex items-center gap-2 text-sm">
        <input
          type="checkbox"
          name="makeDefault"
        />
        Make default
      </label>
      <button class="btn sm:col-span-2">Add address</button>
    </form>
  </section>
</div>
