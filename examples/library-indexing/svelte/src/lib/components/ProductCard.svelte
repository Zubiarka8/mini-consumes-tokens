<script>
  import { formatPrice } from '../format.js';
  import { addToCart } from '../cart.svelte.js';

  let { product } = $props();
</script>

<article class="product-card">
  <a href="/products/{product.id}">{product.name}</a>
  <span>{formatPrice(product.price)}</span>
  <button onclick={() => addToCart(product)}>Add</button>
</article>

<style>
  .product-card {
    display: flex;
    gap: 1rem;
  }
</style>
