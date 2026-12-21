<script setup lang="ts">
const route = useRoute();
const { data, error, status } = await useFetch("/api/products", {
  query: computed(() => route.query),
});
const form = reactive({
  q: String(route.query.q ?? ""),
  category: String(route.query.category ?? ""),
  sort: String(route.query.sort ?? "name"),
  in_stock: route.query.in_stock === "1",
});
function search() {
  navigateTo({
    query: {
      q: form.q || undefined,
      category: form.category || undefined,
      sort: form.sort,
      in_stock: form.in_stock ? "1" : undefined,
    },
  });
}
</script>

<template>
  <h1 class="h2">Catalog</h1>
  <form
    class="row g-2 align-items-end mb-4"
    role="search"
    @submit.prevent="search"
  >
    <div class="col-12 col-md-4">
      <label
        class="form-label"
        for="q"
      >
        Search
      </label>
      <input
        id="q"
        v-model="form.q"
        class="form-control"
        type="search"
        placeholder="Name or description"
      />
    </div>
    <div class="col-6 col-md-3">
      <label
        class="form-label"
        for="category"
      >
        Category
      </label>
      <select
        id="category"
        v-model="form.category"
        class="form-select"
      >
        <option value="">All</option>
        <option
          v-for="item in data?.categories"
          :key="item.slug"
          :value="item.slug"
        >
          {{ item.name }}
        </option>
      </select>
    </div>
    <div class="col-6 col-md-2">
      <label
        class="form-label"
        for="sort"
      >
        Sort
      </label>
      <select
        id="sort"
        v-model="form.sort"
        class="form-select"
      >
        <option value="name">Name</option>
        <option value="price_asc">Price: low to high</option>
        <option value="price_desc">Price: high to low</option>
      </select>
    </div>
    <div class="col-6 col-md-2 form-check ms-2 mb-2">
      <input
        id="in-stock"
        v-model="form.in_stock"
        class="form-check-input"
        type="checkbox"
      />
      <label
        class="form-check-label"
        for="in-stock"
      >
        In stock only
      </label>
    </div>
    <div class="col-12 col-md-auto">
      <button
        class="btn btn-primary w-100"
        type="submit"
      >
        Apply
      </button>
    </div>
  </form>
  <div
    v-if="error"
    class="alert alert-danger"
    role="alert"
  >
    The catalog could not load. {{ errorMessage(error) }}
  </div>
  <p
    v-else-if="status === 'pending'"
    role="status"
  >
    Loading products…
  </p>
  <p
    v-else-if="!data?.items.length"
    class="alert alert-info"
    role="status"
  >
    No products match these filters.
  </p>
  <template v-else>
    <p
      class="text-body-secondary small"
      role="status"
    >
      {{ data.total }} products · page {{ data.page }} of {{ data.pages }}
    </p>
    <div class="row row-cols-1 row-cols-sm-2 row-cols-lg-3 row-cols-xxl-4 g-3">
      <div
        v-for="product in data.items"
        :key="product.id"
        class="col"
      >
        <ProductCard
          :product="product"
          :favorite="data.favorites.includes(product.id)"
        />
      </div>
    </div>
    <nav
      v-if="data.pages > 1"
      class="mt-4"
      aria-label="Catalog pages"
    >
      <ul class="pagination flex-wrap">
        <li
          v-for="page in data.pages"
          :key="page"
          class="page-item"
          :class="{ active: page === data.page }"
        >
          <NuxtLink
            class="page-link"
            :to="{ query: { ...route.query, page } }"
            :aria-current="page === data.page ? 'page' : undefined"
          >
            {{ page }}
          </NuxtLink>
        </li>
      </ul>
    </nav>
  </template>
</template>
