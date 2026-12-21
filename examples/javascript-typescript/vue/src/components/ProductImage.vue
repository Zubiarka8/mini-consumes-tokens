<script setup>
import { ref, watch } from "vue";

const PLACEHOLDER = "/icon.svg";
const props = defineProps({ image: { type: Object, required: true } });
const src = ref(props.image.path);
watch(
  () => props.image.path,
  (path) => (src.value = path),
);
</script>

<template>
  <img
    :src="src"
    :alt="image.alt_text"
    loading="lazy"
    width="320"
    height="240"
    @error="src = PLACEHOLDER"
  />
</template>
