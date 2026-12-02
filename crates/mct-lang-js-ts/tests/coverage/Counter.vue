<template>
  <section>
    <CountLabel :value="count" />
    <button @click="increment">+</button>
  </section>
</template>

<script setup lang="ts">
import { ref } from "vue";
import CountLabel from "./CountLabel.vue";

const count = ref(0);

function increment(): void {
  count.value += 1;
}
</script>
