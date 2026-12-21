<script setup lang="ts">
defineProps<{
  quote: {
    subtotal_cents: number;
    member_discount_cents?: number;
    coupon_discount_cents?: number;
    discount_cents?: number;
    shipping_cents: number;
    total_cents: number;
  };
}>();
const { formatPrice } = usePrice();
</script>

<template>
  <dl class="row mb-3">
    <dt class="col-7 fw-normal">Subtotal</dt>
    <dd class="col-5 text-end">{{ formatPrice(quote.subtotal_cents) }}</dd>
    <template v-if="quote.member_discount_cents">
      <dt class="col-7 fw-normal">Member discount</dt>
      <dd class="col-5 text-end">
        −{{ formatPrice(quote.member_discount_cents) }}
      </dd>
    </template>
    <template v-if="quote.coupon_discount_cents">
      <dt class="col-7 fw-normal">Coupon</dt>
      <dd class="col-5 text-end">
        −{{ formatPrice(quote.coupon_discount_cents) }}
      </dd>
    </template>
    <template v-if="quote.discount_cents">
      <dt class="col-7 fw-normal">Discounts</dt>
      <dd class="col-5 text-end">−{{ formatPrice(quote.discount_cents) }}</dd>
    </template>
    <dt class="col-7 fw-normal">Shipping</dt>
    <dd class="col-5 text-end">
      {{ quote.shipping_cents ? formatPrice(quote.shipping_cents) : "Free" }}
    </dd>
    <dt class="col-7">Total</dt>
    <dd class="col-5 text-end fw-bold">{{ formatPrice(quote.total_cents) }}</dd>
  </dl>
</template>
