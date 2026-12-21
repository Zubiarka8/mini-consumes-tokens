<script setup lang="ts">
import type { NuxtError } from "#app";

const props = defineProps<{ error: NuxtError }>();
const titles: Record<number, string> = {
  403: "You do not have access",
  404: "Page not found",
};
const title = computed(
  () => titles[props.error.status ?? 500] ?? "Something went wrong",
);
</script>

<template>
  <NuxtLayout>
    <section
      class="py-5 readable"
      aria-labelledby="error-title"
    >
      <p class="text-body-secondary mb-1">Error {{ error.status }}</p>
      <h1 id="error-title">{{ title }}</h1>
      <p>{{ error.message || error.statusText }}</p>
      <button
        class="btn btn-primary"
        type="button"
        @click="clearError({ redirect: '/' })"
      >
        Back to the catalog
      </button>
    </section>
  </NuxtLayout>
</template>
