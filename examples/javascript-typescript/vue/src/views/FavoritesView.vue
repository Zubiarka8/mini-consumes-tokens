<script setup>
import { api } from "../api/client.js";
import ProductCard from "../components/ProductCard.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useResource } from "../composables/useResource.js";

const {
  data: favorites,
  error,
  loading,
} = useResource(() => api("/favorites"));

function onChange(slug, favorite) {
  if (!favorite)
    favorites.value = favorites.value.filter(
      (product) => product.slug !== slug,
    );
}
</script>

<template>
  <h1>Favorites</h1>
  <StatusMessage
    :loading="loading"
    :error="error"
    :empty="favorites && !favorites.length ? 'You have no favorites yet.' : ''"
  />
  <section
    v-if="favorites?.length"
    class="grid"
  >
    <ProductCard
      v-for="product in favorites"
      :key="product.slug"
      :product="product"
      @favorite-change="onChange"
    />
  </section>
</template>
