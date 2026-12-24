<script setup lang="ts">
defineProps<{ product: { id: string; name: string; priceCents: number } }>();
const { add } = useCart();
</script>

<template>
  <li>
    <NuxtLink :to="`/products/${product.id}`">{{ product.name }}</NuxtLink>
    {{ formatPrice(product.priceCents) }}
    <button @click="add(product.id)">Add</button>
  </li>
</template>
