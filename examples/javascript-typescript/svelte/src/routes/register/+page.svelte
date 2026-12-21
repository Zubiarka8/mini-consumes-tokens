<script>
  import FormAlert from "#lib/components/FormAlert.svelte";
  let { form } = $props();

  const registerFields = [
    ["name", "Name", "text", "name"],
    ["email", "Email", "email", "email"],
    ["password", "Password (8+ characters)", "password", "new-password"],
  ];
  const fields = $derived(form?.fields ?? {});
</script>

<svelte:head><title>Register · Fieldnote Supply</title></svelte:head>
<section class="panel mx-auto max-w-md space-y-4">
  <h1>Create an account</h1>
  <FormAlert {form} />
  <form
    method="POST"
    class="space-y-4"
    novalidate
  >
    {#each registerFields as [name, label, type, autocomplete] (name)}
      <label class="label">
        {label}
        <input
          class="input"
          {type}
          {name}
          {autocomplete}
          value={type === "password" ? "" : (form?.values?.[name] ?? "")}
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
    <button class="btn w-full">Register</button>
  </form>
</section>
