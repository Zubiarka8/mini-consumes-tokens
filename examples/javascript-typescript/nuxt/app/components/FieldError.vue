<script setup lang="ts">
// The message an input's aria-describedby points at (`<id>-error`); rendered
// only while the field is invalid.
defineProps<{ id: string; message?: string }>();
</script>

<template>
  <div
    v-if="message"
    :id="`${id}-error`"
    class="invalid-feedback d-block"
  >
    {{ message }}
  </div>
</template>
