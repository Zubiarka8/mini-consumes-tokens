<script setup lang="ts">
import { ref } from 'vue';
import CounterLabel from './CounterLabel.vue';
const count = ref(0);
function increment() { count.value += 1; }
</script>
<template>
  <button @click="increment"><CounterLabel :count="count" /></button>
</template>
