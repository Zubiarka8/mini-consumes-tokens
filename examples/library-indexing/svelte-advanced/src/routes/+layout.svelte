<script>
  import { setCart } from '#lib/cart.svelte.js';

  /** @type {import('./$types').LayoutProps} */
  let { data, children } = $props();
  const cart = setCart();
</script>

<header>
  <a href="/">Shop</a>
  {#if data.user}Hi {data.user.name}{/if}
  <span>{cart.items.length} in cart</span>
</header>
{@render children()}
