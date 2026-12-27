<script setup lang="ts">
const props = defineProps<{ product: { id: string; name: string; price: number } }>();
const { formatPrice } = usePrice();
const label = computed(() => `${props.product.name} - ${formatPrice(props.product.price)}`);
</script>

<template>
  <article>
    <NuxtLink :to="`/products/${product.id}`">{{ label }}</NuxtLink>
  </article>
</template>
