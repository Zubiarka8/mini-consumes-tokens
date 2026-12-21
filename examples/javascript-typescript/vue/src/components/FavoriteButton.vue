<script setup>
import { ref } from "vue";
import { api } from "../api/client.js";
import { useSessionStore } from "../stores/session.js";

const props = defineProps({
  slug: { type: String, required: true },
  favorite: { type: Boolean, default: false },
});
const emit = defineEmits(["change"]);
const session = useSessionStore();
const active = ref(props.favorite);
const error = ref("");

async function toggle() {
  error.value = "";
  try {
    await api(`/favorites/${props.slug}`, {
      method: active.value ? "DELETE" : "PUT",
      body: active.value ? undefined : {},
    });
    active.value = !active.value;
    emit("change", active.value);
  } catch (failure) {
    error.value = failure.message;
  }
}
</script>

<template>
  <span class="favorite">
    <button
      v-if="session.user"
      type="button"
      :aria-pressed="active"
      @click="toggle"
      class="btn btn-outline-primary"
    >
      {{ active ? "★ Remove favorite" : "☆ Add to favorites" }}
    </button>
    <RouterLink
      v-else
      :to="{ name: 'login', query: { next: $route.fullPath } }"
    >
      Log in to save favorites
    </RouterLink>
    <small
      v-if="error"
      class="text-danger"
      role="alert"
    >
      {{ error }}
    </small>
  </span>
</template>
