<script>
  let { form } = $props();
</script>

{#if form?.message}
  <p
    class={form.fields ? "alert-error" : "alert-success"}
    role={form.fields ? "alert" : "status"}
  >
    {form.message}
  </p>
{/if}
