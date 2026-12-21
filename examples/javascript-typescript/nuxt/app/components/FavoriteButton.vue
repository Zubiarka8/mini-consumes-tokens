<script setup lang="ts">
const props = defineProps<{ productId: number; favorite: boolean }>();
const { user } = useSession();
const active = ref(props.favorite);
const message = ref("");
const route = useRoute();

async function toggle() {
  try {
    await $fetch(`/api/favorites/${props.productId}`, {
      method: active.value ? "DELETE" : "POST",
    });
    active.value = !active.value;
    message.value = active.value
      ? "Saved to favorites"
      : "Removed from favorites";
  } catch (error) {
    message.value = errorMessage(error);
  }
}
</script>

<template>
  <span>
    <button
      v-if="user"
      type="button"
      class="btn btn-outline-danger"
      :aria-pressed="active"
      @click="toggle"
    >
      {{ active ? "♥ Favorite" : "♡ Favorite" }}
    </button>
    <NuxtLink
      v-else
      class="btn btn-outline-secondary"
      :to="{ path: '/login', query: { next: route.fullPath } }"
    >
      Log in to save
    </NuxtLink>
    <span
      class="visually-hidden"
      aria-live="polite"
    >
      {{ message }}
    </span>
  </span>
</template>
