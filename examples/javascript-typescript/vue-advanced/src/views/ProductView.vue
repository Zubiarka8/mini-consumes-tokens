<script setup lang="ts">
import { defineAsyncComponent, ref } from 'vue';
import QuantityInput from '../components/QuantityInput.vue';
import { useFetch } from '../composables/useFetch.ts';
import { formatPrice } from '../format.ts';
import { useCart } from '../state/cart.ts';
import type { Product } from '../types.ts';

const props = defineProps<{ id: string }>();
const ReviewList = defineAsyncComponent(() => import('../components/ReviewList.vue'));
const { data: product } = useFetch<Product>(() => `/api/products/${props.id}`);
const quantity = ref(1);
const cart = useCart();
</script>

<template>
  <article v-if="product">
    <h1>{{ product.name }}</h1>
    <p>{{ formatPrice(product.priceCents) }}</p>
    <QuantityInput v-model="quantity" />
    <button @click="cart.add(product, quantity)">Add to cart</button>
    <Suspense>
      <ReviewList :product-id="product.id" />
    </Suspense>
  </article>
</template>
