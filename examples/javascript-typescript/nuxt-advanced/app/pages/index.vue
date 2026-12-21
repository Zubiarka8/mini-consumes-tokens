<script setup lang="ts">
const { data: products, status } = await useFetch('/api/products');
</script>

<template>
  <p v-if="status === 'pending'">Loading…</p>
  <ul v-else>
    <ProductCard v-for="product in products" :key="product.id" :product="product" />
  </ul>
</template>
