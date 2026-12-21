<script setup>
import { onMounted } from "vue";
import AppHeader from "./components/AppHeader.vue";
import { useCartStore } from "./stores/cart.js";

const cart = useCartStore();
onMounted(() => cart.load().catch(() => {}));
</script>

<template>
  <AppHeader />
  <main
    id="main"
    class="container py-4"
  >
    <RouterView />
  </main>
  <footer class="container py-4 small text-body-secondary border-top">
    Fictional shop for indexing tests. Product photos:
    <a href="/photos/CREDITS.md">credits and licenses</a>
    .
  </footer>
</template>
