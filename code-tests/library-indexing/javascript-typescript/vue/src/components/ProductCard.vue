<script setup>
defineProps({ product: { type: Object, required: true } });
defineEmits(['add']);
</script>
<template>
  <article>
    <h2>{{ product.name }}</h2><p>{{ product.price }}</p>
    <button type="button" @click="$emit('add', product)">Add to cart</button>
  </article>
</template>
