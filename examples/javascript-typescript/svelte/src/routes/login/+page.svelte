<script>
  import FormAlert from "#lib/components/FormAlert.svelte";
  let { form } = $props();
</script>

<svelte:head><title>Log in · Fieldnote Supply</title></svelte:head>
<section class="panel mx-auto max-w-md space-y-4">
  <h1>Log in</h1>
  <FormAlert {form} />
  <form
    method="POST"
    class="space-y-4"
  >
    <label class="label">
      Email
      <input
        class="input"
        type="email"
        name="email"
        autocomplete="email"
        required
        value={form?.values?.email ?? ""}
      />
    </label>
    <label class="label">
      Password
      <input
        class="input"
        type="password"
        name="password"
        autocomplete="current-password"
        required
      />
    </label>
    <button class="btn w-full">Log in</button>
  </form>
  <p class="text-sm">
    New here? <a href="/register">Create an account</a>
    . Your guest cart comes with you.
  </p>
</section>
