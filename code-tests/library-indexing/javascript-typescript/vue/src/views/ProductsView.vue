<script setup>
import ProductCard from '../components/ProductCard.vue';
import { useProducts } from '../stores/products';
const products = useProducts();
</script>
<template>
  <main>
    <label>Search products <input v-model="products.query" /></label>
    <p>Cart total: {{ products.total }}</p>
    <ProductCard v-for="product in products.filteredItems" :key="product.id" :product="product" @add="products.add" />
  </main>
</template>
