<script>
  import { getCart } from '#lib/cart.svelte.js';

  /** @type {import('./$types').PageProps} */
  let { data } = $props();
  const cart = getCart();
</script>

<ul>
  {#each data.products as product (product.id)}
    <li>
      <a href="/products/{product.id}">{product.name}</a>
      <button onclick={() => cart.add(product)}>Add</button>
    </li>
  {/each}
</ul>
