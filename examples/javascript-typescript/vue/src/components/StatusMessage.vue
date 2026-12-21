<script setup>
defineProps({
  error: { type: [Object, String], default: null },
  loading: { type: Boolean, default: false },
  empty: { type: String, default: "" },
});
</script>

<template>
  <p
    v-if="loading"
    class="status"
    role="status"
  >
    Loading…
  </p>
  <p
    v-else-if="error"
    class="status text-danger"
    role="alert"
  >
    {{ typeof error === "string" ? error : error.message }}
  </p>
  <p
    v-else-if="empty"
    class="status"
  >
    {{ empty }}
  </p>
</template>
