<script>
  import { enhance } from "$app/forms";
  import { formatPrice } from "#lib/format.js";
  import { withFeedback } from "#lib/feedback.svelte.js";
  import FavoriteButton from "./FavoriteButton.svelte";
  import StockBadge from "./StockBadge.svelte";

  let { product, favorite = false, signedIn = false } = $props();
</script>

<article
  class="flex h-full flex-col overflow-hidden rounded-lg border border-border bg-card"
>
  <a
    href="/products/{product.slug}"
    class="block aspect-[4/3] bg-muted"
  >
    <img
      src={product.photo.src}
      alt={product.photo.alt}
      loading="lazy"
      width="400"
      height="300"
      class="h-full w-full object-cover"
    />
  </a>
  <div class="flex flex-1 flex-col gap-2 p-4">
    <p class="text-xs uppercase tracking-wide text-muted-foreground">
      {product.category}
    </p>
    <h2>
      <a
        href="/products/{product.slug}"
        class="text-foreground"
      >
        {product.name}
      </a>
    </h2>
    <p class="text-sm text-muted-foreground">{product.summary}</p>
    <div class="mt-auto flex items-center justify-between pt-2">
      <span class="text-lg font-semibold">{formatPrice(product.price)}</span>
      <StockBadge
        stock={product.stock}
        membersOnly={product.membersOnly}
      />
    </div>
    <div class="flex flex-wrap gap-2">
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
          disabled={product.stock === 0}
        >
          Add to cart
        </button>
      </form>
      <FavoriteButton
        productId={product.id}
        {favorite}
        {signedIn}
        next="/products/{product.slug}"
      />
    </div>
  </div>
</article>
