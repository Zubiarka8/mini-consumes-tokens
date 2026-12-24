<script>
  import CartSummary from '#lib/components/CartSummary.svelte';

  let { children } = $props();
</script>

<header>
  <a href="/">Catalogue</a>
  <CartSummary />
</header>

<main>
  {@render children()}
</main>
