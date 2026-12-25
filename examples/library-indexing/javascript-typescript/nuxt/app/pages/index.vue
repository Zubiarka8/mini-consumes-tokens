<script setup lang="ts">
const search = ref('');
const { data: products, status } = await useFetch('/api/products', {
  query: { q: search },
});
</script>

<template>
  <section>
    <input v-model="search" placeholder="Search" />
    <p v-if="status === 'pending'">Loading…</p>
    <ProductCard v-for="product in products" :key="product.id" :product="product" />
  </section>
</template>
