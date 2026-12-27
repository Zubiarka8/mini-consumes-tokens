<script setup lang="ts">
import { useCart } from '../state/cart.ts';

const cart = useCart();
</script>

<template>
  <h1>Admin</h1>
  <p>{{ cart.lines.value.length }} lines in this session's cart.</p>
</template>
