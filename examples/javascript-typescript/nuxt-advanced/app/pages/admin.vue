<script setup lang="ts">
definePageMeta({ middleware: 'admin' });

const { $api } = useNuxtApp();
const name = ref('');
const priceCents = ref(0);

async function create() {
  await $api('/api/products', { method: 'POST', body: { name: name.value, priceCents: priceCents.value } });
  await refreshNuxtData();
}
</script>

<template>
  <form @submit.prevent="create">
    <input v-model="name" />
    <input v-model.number="priceCents" type="number" min="0" />
    <button>Create</button>
  </form>
</template>
