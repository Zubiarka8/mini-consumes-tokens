<script>
  import { enhance } from "$app/forms";
  import { formatPrice } from "#lib/format.js";
  import { withFeedback } from "#lib/feedback.svelte.js";
  import FavoriteButton from "#lib/components/FavoriteButton.svelte";
  import Gallery from "#lib/components/Gallery.svelte";
  import StockBadge from "#lib/components/StockBadge.svelte";

  let { data } = $props();
  const product = $derived(data.product);
</script>

<svelte:head><title>{product.name} · Fieldnote Supply</title></svelte:head>

<nav
  aria-label="Breadcrumb"
  class="mb-4 text-sm"
>
  <a href="/">Catalog</a>
  /
  <a href="/?category={product.categorySlug}">{product.category}</a>
</nav>
<div class="grid gap-8 md:grid-cols-2">
  <Gallery
    photos={product.photos}
    name={product.name}
  />
  <section class="space-y-4">
    <h1>{product.name}</h1>
    <div class="flex items-center gap-4">
      <span class="text-2xl font-semibold">{formatPrice(product.price)}</span>
      <StockBadge
        stock={product.stock}
        membersOnly={product.membersOnly}
      />
    </div>
    <p>{product.description}</p>
    <form
      method="POST"
      action="?/addToCart"
      use:enhance={withFeedback}
      class="flex items-end gap-3"
    >
      <input
        type="hidden"
        name="productId"
        value={product.id}
      />
      <label class="label w-24">
        Quantity
        <input
          class="input"
          type="number"
          name="quantity"
          min="1"
          max={Math.max(1, product.stock)}
          value="1"
        />
      </label>
      <button
        class="btn"
        disabled={product.stock === 0}
      >
        Add to cart
      </button>
    </form>
    <FavoriteButton
      productId={product.id}
      favorite={data.favorite}
      signedIn={Boolean(data.user)}
      next="/products/{product.slug}"
    />
    <p class="text-xs text-muted-foreground">
      Photos are credited in <a href="/photos/CREDITS.md">CREDITS.md</a>
      .
    </p>
  </section>
</div>
