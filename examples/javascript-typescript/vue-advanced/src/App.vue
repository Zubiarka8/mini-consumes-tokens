<script setup lang="ts">
import { RouterLink, RouterView } from 'vue-router';
import { useCart } from './state/cart.ts';
import { formatPrice } from './format.ts';

const cart = useCart();
</script>

<template>
  <header>
    <RouterLink :to="{ name: 'catalog' }">Shop</RouterLink>
    <span>{{ cart.count.value }} items, {{ formatPrice(cart.total.value) }}</span>
  </header>
  <RouterView />
</template>
