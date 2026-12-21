<script>
  import { enhance } from "$app/forms";
  import { withFeedback } from "#lib/feedback.svelte.js";

  let { productId, favorite = false, signedIn = false, next = "/" } = $props();
</script>

{#if signedIn}
  <form
    method="POST"
    action="?/toggleFavorite"
    use:enhance={withFeedback}
  >
    <input
      type="hidden"
      name="productId"
      value={productId}
    />
    <button
      class="btn-ghost"
      aria-pressed={favorite}
    >
      {favorite ? "★ Saved" : "☆ Save"}
    </button>
  </form>
{:else}
  <a
    class="btn-ghost"
    href="/login?next={encodeURIComponent(next)}"
  >
    Log in to save
  </a>
{/if}
