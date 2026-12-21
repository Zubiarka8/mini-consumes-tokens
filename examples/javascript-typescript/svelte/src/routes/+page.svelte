<script>
  import { page } from "$app/state";
  import ProductCard from "#lib/components/ProductCard.svelte";

  let { data } = $props();
  const sorts = {
    name: "Name",
    price_asc: "Price: low to high",
    price_desc: "Price: high to low",
    newest: "Newest",
  };

  function pageHref(number) {
    const params = new URLSearchParams(page.url.searchParams);
    params.set("page", String(number));
    return `?${params}`;
  }
</script>

<svelte:head><title>Catalog · Fieldnote Supply</title></svelte:head>

<h1>Catalog</h1>
<form
  method="GET"
  role="search"
  data-sveltekit-keepfocus
  class="panel mt-4 grid gap-4 sm:grid-cols-2 lg:grid-cols-5 lg:items-end"
>
  <label class="label lg:col-span-2">
    Search
    <input
      class="input"
      type="search"
      name="q"
      value={data.filters.q}
      placeholder="Name or description"
    />
  </label>
  <label class="label">
    Category
    <select
      class="input"
      name="category"
    >
      <option value="">All categories</option>
      {#each data.categories as category (category.slug)}<option
          value={category.slug}
          selected={category.slug === data.filters.category}
        >
          {category.name}
        </option>{/each}
    </select>
  </label>
  <label class="label">
    Sort
    <select
      class="input"
      name="sort"
    >
      {#each Object.entries(sorts) as [value, label] (value)}<option
          {value}
          selected={value === data.filters.sort}
        >
          {label}
        </option>{/each}
    </select>
  </label>
  <div class="flex items-center justify-between gap-3">
    <label class="flex items-center gap-2 text-sm">
      <input
        type="checkbox"
        name="in_stock"
        checked={data.filters.inStock}
      />
      In stock
    </label>
    <button class="btn">Apply</button>
  </div>
</form>

<p
  class="mt-6 text-sm text-muted-foreground"
  aria-live="polite"
>
  {data.catalog.total} products
</p>
{#if data.catalog.items.length}
  <ul class="mt-3 grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
    {#each data.catalog.items as product (product.id)}
      <li>
        <ProductCard
          {product}
          favorite={data.favorites.includes(product.id)}
          signedIn={Boolean(data.user)}
        />
      </li>
    {/each}
  </ul>
  {#if data.catalog.pages > 1}
    <nav
      aria-label="Pagination"
      class="mt-8 flex justify-center gap-2"
    >
      {#each Array.from({ length: data.catalog.pages }, (_, i) => i + 1) as number (number)}
        <a
          href={pageHref(number)}
          class={number === data.catalog.page ? "btn" : "btn-ghost"}
          aria-current={number === data.catalog.page ? "page" : undefined}
        >
          {number}
        </a>
      {/each}
    </nav>
  {/if}
{:else}
  <div
    class="panel mt-3 text-center"
    role="status"
  >
    <h2>No products match</h2>
    <p class="text-sm text-muted-foreground">
      Try another search or <a href="/">clear the filters</a>
      .
    </p>
  </div>
{/if}
