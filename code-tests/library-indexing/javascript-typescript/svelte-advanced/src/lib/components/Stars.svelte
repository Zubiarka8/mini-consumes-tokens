<script>
  /** @type {{ value: number; label?: import('svelte').Snippet<[number]> }} */
  let { value, label } = $props();
  const filled = $derived(Math.round(value));
</script>

<span aria-label="{value} out of 5">{'★'.repeat(filled)}{'☆'.repeat(5 - filled)}</span>
{#if label}{@render label(value)}{/if}
