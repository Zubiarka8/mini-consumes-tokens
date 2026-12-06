<script setup lang="ts">
const route = useRoute();
const { data: product, error } = await useFetch(`/api/products/${route.params.id}`);
if (error.value) throw createError({ statusCode: 404, statusMessage: 'Product not found', fatal: true });
useSeoMeta({ title: () => product.value?.name ?? 'Product' });
</script>

<template>
  <article v-if="product">
    <h1>{{ product.name }}</h1>
    <p>{{ formatPrice(product.priceCents) }}</p>
  </article>
</template>
