<script setup lang="ts">
const route = useRoute();
const { formatPrice } = usePrice();
const { data: product, error } = await useFetch(`/api/products/${route.params.id}`);
</script>

<template>
  <p v-if="error">Product not found.</p>
  <article v-else-if="product">
    <h1>{{ product.name }}</h1>
    <p>{{ formatPrice(product.price) }}</p>
  </article>
</template>
