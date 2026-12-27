<script setup lang="ts">
const quantity = defineModel<number>({ default: 1 });
</script>

<template>
  <label>
    Quantity
    <input v-model.number="quantity" type="number" min="1" />
  </label>
</template>
