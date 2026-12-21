<script setup lang="ts">
definePageMeta({ middleware: "auth" });
const { data, error } = await useFetch("/api/favorites");
</script>

<template>
  <h1>Favorites</h1>
  <div
    v-if="error"
    class="alert alert-danger"
    role="alert"
  >
    {{ errorMessage(error) }}
  </div>
  <p
    v-else-if="!data?.length"
    class="alert alert-info"
    role="status"
  >
    No favorites yet. Use the heart on any product to save it.
  </p>
  <div
    v-else
    class="row row-cols-1 row-cols-sm-2 row-cols-lg-3 row-cols-xxl-4 g-3"
  >
    <div
      v-for="product in data"
      :key="product.id"
      class="col"
    >
      <ProductCard
        :product="product"
        :favorite="true"
      />
    </div>
  </div>
</template>
