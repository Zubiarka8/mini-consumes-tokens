<script>
  import { enhance } from '$app/forms';
  import Stars from '#lib/components/Stars.svelte';

  /** @type {import('./$types').PageProps} */
  let { data, form } = $props();
</script>

<h1>{data.product.name}</h1>
<Stars value={data.average}>
  {#snippet label(value)}<small>{value} average</small>{/snippet}
</Stars>

<form method="POST" action="?/review" use:enhance>
  {#if form?.message}<p role="alert">{form.message}</p>{/if}
  <input name="author" value={form?.values?.author ?? ''} />
  <input name="rating" type="number" min="1" max="5" value={form?.values?.rating ?? ''} />
  <textarea name="text">{form?.values?.text ?? ''}</textarea>
  <button>Post review</button>
</form>
