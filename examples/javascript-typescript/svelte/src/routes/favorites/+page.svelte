<script>
  import { enhance } from "$app/forms";
  import { formatPrice } from "#lib/format.js";
  import { withFeedback } from "#lib/feedback.svelte.js";
  let { data } = $props();
</script>

<svelte:head><title>Favorites · Fieldnote Supply</title></svelte:head>
<h1>Favorites</h1>
{#if data.favorites.length}
  <ul class="panel mt-6 divide-y divide-border">
    {#each data.favorites as product (product.id)}
      <li class="flex flex-wrap items-center justify-between gap-3 py-3">
        <a href="/products/{product.slug}">{product.name}</a>
        <span class="flex items-center gap-2">
          <span class="font-medium">{formatPrice(product.price)}</span>
          <form
            method="POST"
            action="?/addToCart"
            use:enhance={withFeedback}
          >
            <input
              type="hidden"
              name="productId"
              value={product.id}
            />
            <button
              class="btn"
              disabled={!product.stock}
            >
              Add to cart
            </button>
          </form>
          <form
            method="POST"
            action="?/toggleFavorite"
            use:enhance={withFeedback}
          >
            <input
              type="hidden"
              name="productId"
              value={product.id}
            />
            <button class="btn-ghost">Remove</button>
          </form>
        </span>
      </li>
    {/each}
  </ul>
{:else}
  <p
    class="panel mt-6"
    role="status"
  >
    No favorites yet. Use ☆ Save in the <a href="/">catalog</a>
    .
  </p>
{/if}
