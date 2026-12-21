<script setup>
import { api, queryString } from "../api/client.js";
import ProductCard from "../components/ProductCard.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useCatalogQuery } from "../composables/useCatalogQuery.js";
import { useResource } from "../composables/useResource.js";

const { filters, update } = useCatalogQuery();
const { data: categories } = useResource(() => api("/categories"));
const {
  data: result,
  error,
  loading,
} = useResource(() => api(`/products${queryString(filters.value)}`), filters);
</script>

<template>
  <h1>Catalog</h1>
  <form
    class="filters"
    role="search"
    @submit.prevent="update({ q: $event.target.q.value })"
  >
    <label class="form-label">
      Search
      <input
        name="q"
        type="search"
        :value="filters.q"
        placeholder="Name or description"
        class="form-control"
      />
    </label>
    <label class="form-label">
      Category
      <select
        :value="filters.category"
        @change="update({ category: $event.target.value })"
        class="form-select"
      >
        <option value="">All</option>
        <option
          v-for="category in categories ?? []"
          :key="category.slug"
          :value="category.slug"
        >
          {{ category.name }}
        </option>
      </select>
    </label>
    <label class="form-label">
      Sort
      <select
        :value="filters.sort"
        @change="update({ sort: $event.target.value })"
        class="form-select"
      >
        <option value="name">Name</option>
        <option value="price">Price: low to high</option>
        <option value="-price">Price: high to low</option>
      </select>
    </label>
    <label class="form-check">
      <input
        type="checkbox"
        :checked="filters.in_stock === '1'"
        @change="update({ in_stock: $event.target.checked ? '1' : '' })"
        class="form-check-input"
      />
      In stock only
    </label>
    <button
      type="submit"
      class="btn btn-primary"
    >
      Search
    </button>
  </form>
  <StatusMessage
    :loading="loading && !result"
    :error="error"
    :empty="result && !result.total ? 'No products match your search.' : ''"
  />
  <section
    v-if="result?.total"
    class="grid"
    aria-label="Products"
  >
    <ProductCard
      v-for="product in result.items"
      :key="product.slug"
      :product="product"
    />
  </section>
  <nav
    v-if="result && result.pages > 1"
    class="pager"
    aria-label="Pages"
  >
    <RouterLink
      class="btn btn-outline-primary"
      v-if="result.page > 1"
      :to="{ query: { ...$route.query, page: result.page - 1 } }"
    >
      Previous
    </RouterLink>
    <span>Page {{ result.page }} of {{ result.pages }}</span>
    <RouterLink
      class="btn btn-outline-primary"
      v-if="result.page < result.pages"
      :to="{ query: { ...$route.query, page: result.page + 1 } }"
    >
      Next
    </RouterLink>
  </nav>
</template>
