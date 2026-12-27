<script setup lang="ts">
const { count } = useCart();
</script>

<template>
  <NuxtLayout>
    <header><NuxtLink to="/">Shop</NuxtLink> {{ count }} in cart</header>
    <NuxtPage />
  </NuxtLayout>
</template>
