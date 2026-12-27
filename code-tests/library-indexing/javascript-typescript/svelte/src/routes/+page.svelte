<script>
  import ProductCard from '#lib/components/ProductCard.svelte';

  let { data } = $props();
</script>

<form method="GET">
  <input name="q" value={data.query} placeholder="Search" />
</form>

{#each data.products as product (product.id)}
  <ProductCard {product} />
{:else}
  <p>No products match.</p>
{/each}
