<script>
  import { formatPrice } from "#lib/format.js";
  let { totals } = $props();
</script>

<dl class="space-y-1 text-sm">
  <div class="flex justify-between">
    <dt>Subtotal</dt>
    <dd>{formatPrice(totals.subtotal)}</dd>
  </div>
  {#if totals.memberDiscount}<div class="flex justify-between text-success">
      <dt>Member discount</dt>
      <dd>−{formatPrice(totals.memberDiscount)}</dd>
    </div>{/if}
  {#if totals.couponDiscount}<div class="flex justify-between text-success">
      <dt>Coupon</dt>
      <dd>−{formatPrice(totals.couponDiscount)}</dd>
    </div>{/if}
  <div class="flex justify-between">
    <dt>Shipping</dt>
    <dd>{totals.shipping ? formatPrice(totals.shipping) : "Free"}</dd>
  </div>
  <div
    class="flex justify-between border-t border-border pt-2 text-base font-semibold"
  >
    <dt>Total</dt>
    <dd>{formatPrice(totals.total)}</dd>
  </div>
</dl>
