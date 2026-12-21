<script setup>
import { computed } from "vue";
import { useRoute } from "vue-router";
import ProductImage from "./ProductImage.vue";

const props = defineProps({ images: { type: Array, required: true } });
const route = useRoute();
// ?image=N selects a photo with plain links; out-of-range values fall back to the first one.
const index = computed(() => {
  const wanted = Number.parseInt(route.query.image, 10);
  return wanted >= 0 && wanted < props.images.length ? wanted : 0;
});
</script>

<template>
  <figure class="gallery">
    <ProductImage :image="images[index]" />
    <figcaption>{{ images[index].alt_text }}</figcaption>
    <nav
      v-if="images.length > 1"
      aria-label="Photos"
    >
      <RouterLink
        v-for="(image, position) in images"
        :key="image.path"
        class="btn btn-outline-secondary"
        :to="{ query: { ...route.query, image: position } }"
        :aria-current="position === index ? 'true' : undefined"
      >
        Photo {{ position + 1 }}
      </RouterLink>
    </nav>
  </figure>
</template>
