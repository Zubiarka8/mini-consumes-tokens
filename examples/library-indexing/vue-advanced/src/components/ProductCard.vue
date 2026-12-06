<script setup lang="ts">
import type { Product } from '../types.ts';
import { formatPrice } from '../format.ts';

defineProps<{ product: Product }>();
const emit = defineEmits<{ add: [product: Product] }>();
</script>

<template>
  <li>
    <RouterLink :to="{ name: 'product', params: { id: product.id } }">{{ product.name }}</RouterLink>
    {{ formatPrice(product.priceCents) }}
    <button @click="emit('add', product)">Add</button>
  </li>
</template>
