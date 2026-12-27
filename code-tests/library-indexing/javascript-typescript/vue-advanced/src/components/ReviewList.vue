<script setup lang="ts">
import { useFetch } from '../composables/useFetch.ts';

const props = defineProps<{ productId: string }>();
const { data: reviews } = useFetch<{ author: string; text: string }[]>(() => `/api/products/${props.productId}/reviews`);
</script>

<template>
  <ul>
    <li v-for="review in reviews ?? []" :key="review.author">{{ review.text }}</li>
  </ul>
</template>
