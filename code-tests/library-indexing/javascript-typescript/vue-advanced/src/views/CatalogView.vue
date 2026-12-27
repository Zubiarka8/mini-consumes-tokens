<script setup lang="ts">
import { computed } from 'vue';
import ProductCard from '../components/ProductCard.vue';
import { useDebounced } from '../composables/useDebounced.ts';
import { useFetch } from '../composables/useFetch.ts';
import { useCart } from '../state/cart.ts';
import type { Product } from '../types.ts';

const query = useDebounced('');
const url = computed(() => `/api/products?q=${encodeURIComponent(query.value)}`);
const { data: products, error } = useFetch<Product[]>(url);
const cart = useCart();
</script>

<template>
  <input v-model="query" type="search" placeholder="Search" />
  <p v-if="error">Could not load products.</p>
  <ul v-else>
    <ProductCard v-for="product in products ?? []" :key="product.id" :product="product" @add="cart.add" />
  </ul>
</template>
