<script>
  import { cart, cartTotal, formatPrice } from '#lib';

  let count = $derived(cart.items.length);
</script>

<p>{count} item(s), {formatPrice(cartTotal())}</p>
