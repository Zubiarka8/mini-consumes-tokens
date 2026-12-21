<script setup>
// A labelled input with its own error text: aria-invalid and aria-describedby
// point assistive tech at the message.
defineProps({
  id: { type: String, required: true },
  label: { type: String, required: true },
  error: { type: String, default: "" },
  hint: { type: String, default: "" },
});
defineOptions({ inheritAttrs: false });
const model = defineModel({ type: String, default: "" });
defineEmits(["edit"]);
</script>

<template>
  <div>
    <label
      class="form-label"
      :for="id"
    >
      {{ label }}
    </label>
    <input
      :id="id"
      v-model="model"
      v-bind="$attrs"
      class="form-control"
      :class="{ 'is-invalid': error }"
      :aria-invalid="error ? 'true' : 'false'"
      :aria-describedby="
        [hint && `${id}-hint`, error && `${id}-error`]
          .filter(Boolean)
          .join(' ') || undefined
      "
      @input="$emit('edit')"
    />
    <div
      v-if="hint"
      :id="`${id}-hint`"
      class="form-text"
    >
      {{ hint }}
    </div>
    <div
      v-if="error"
      :id="`${id}-error`"
      class="invalid-feedback d-block"
    >
      {{ error }}
    </div>
  </div>
</template>
