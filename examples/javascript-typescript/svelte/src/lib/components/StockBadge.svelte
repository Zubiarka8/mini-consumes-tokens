<script>
  let { stock, membersOnly = false } = $props();
  const label = $derived(
    stock === 0
      ? "Out of stock"
      : stock < 5
        ? `Only ${stock} left`
        : "In stock",
  );
</script>

<span class="flex flex-wrap gap-1 text-xs">
  {#if membersOnly}<span
      class="rounded bg-primary/10 px-2 py-0.5 font-medium text-primary"
    >
      Members only
    </span>{/if}
  <span
    class="rounded px-2 py-0.5 font-medium {stock === 0
      ? 'bg-destructive/10 text-destructive'
      : 'bg-success/10 text-success'}"
  >
    {label}
  </span>
</span>
