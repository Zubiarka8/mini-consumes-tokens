<script setup lang="ts">
import type { NuxtError } from '#app';

const props = defineProps<{ error: NuxtError }>();
</script>

<template>
  <h1>{{ props.error.statusCode }}</h1>
  <button @click="clearError({ redirect: '/' })">Back to the shop</button>
</template>
